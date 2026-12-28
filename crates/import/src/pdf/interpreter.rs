//! Runs the text operators of page content streams.

use std::{collections::HashMap, rc::Rc};

use lopdf::{
    Dictionary, Document, Object, ObjectId, Stream,
    content::{Content, Operation},
    decode_text_string,
};

use super::{
    font::Font,
    glyph::{Glyph, GlyphSize, PageArea},
    matrix::Matrix,
    objects,
    page_text::PageText,
};
use crate::ImportError;

/// How deep forms may contain each other.
const MAX_FORM_DEPTH: usize = 50;
/// US Letter, which applies to pages without a size.
const DEFAULT_PAGE: [f32; 4] = [0.0, 0.0, 612.0, 792.0];

/// Extracts the glyphs of the pages of one document.
pub(super) struct Extractor<'d> {
    document: &'d Document,
    /// Loaded fonts by the address of their dictionary, which the document keeps in place.
    fonts: HashMap<*const Dictionary, Rc<Font>>,
}

impl<'d> Extractor<'d> {
    pub(super) fn new(document: &'d Document) -> Self {
        Self {
            document,
            fonts: HashMap::new(),
        }
    }

    pub(super) fn page_glyphs(&mut self, id: ObjectId) -> Result<Vec<Glyph>, ImportError> {
        let document = self.document;
        let page = document.get_dictionary(id)?;
        let resources = objects::page_node_with(document, page, "Resources")
            .and_then(|node| objects::dictionary(document, node, "Resources"));
        let content =
            document.get_page_content_with_limit(id, lopdf::DEFAULT_MAX_DECOMPRESSED_SIZE)?;
        let mut interpreter = Interpreter {
            fonts: self,
            area: page_area(document, page),
            states: vec![State::default()],
            marks: Vec::new(),
            form_depth: 0,
            text: PageText::default(),
        };
        interpreter.run(&content, resources);
        Ok(interpreter.text.into_glyphs())
    }

    fn font(&mut self, dictionary: &'d Dictionary) -> Rc<Font> {
        let document = self.document;
        let font = self
            .fonts
            .entry(std::ptr::from_ref(dictionary))
            .or_insert_with(|| Rc::new(Font::load(document, dictionary)));
        Rc::clone(font)
    }
}

/// The crop box within the media box.
fn page_area(document: &Document, page: &Dictionary) -> PageArea {
    let page_box = |key: &str| {
        let node = objects::page_node_with(document, page, key)?;
        objects::rectangle(document, node, key)
    };
    let media = page_box("MediaBox").unwrap_or(DEFAULT_PAGE);
    let crop = page_box("CropBox").unwrap_or(media);
    let (left, bottom) = (media[0].max(crop[0]), media[1].max(crop[1]));
    let rotation = objects::page_node_with(document, page, "Rotate")
        .and_then(|node| objects::entry(document, node, "Rotate")?.as_i64().ok())
        .filter(|angle| angle % 90 == 0)
        .and_then(|angle| u16::try_from(angle.rem_euclid(360)).ok());
    PageArea {
        left,
        bottom,
        width: media[2].min(crop[2]) - left,
        height: media[3].min(crop[3]) - bottom,
        rotation: rotation.unwrap_or(0),
    }
}

#[derive(Clone)]
struct State {
    /// The current transformation matrix.
    ctm: Matrix,
    /// The text and text line matrices, only within a text object.
    text_matrices: Option<(Matrix, Matrix)>,
    font: Option<Rc<Font>>,
    font_size: f32,
    character_spacing: f32,
    word_spacing: f32,
    /// A factor: 1 is the normal width.
    horizontal_scale: f32,
    leading: f32,
    rise: f32,
}

impl Default for State {
    fn default() -> Self {
        Self {
            ctm: Matrix::IDENTITY,
            text_matrices: None,
            font: None,
            font_size: 0.0,
            character_spacing: 0.0,
            word_spacing: 0.0,
            horizontal_scale: 1.0,
            leading: 0.0,
            rise: 0.0,
        }
    }
}

/// A marked content sequence. An `ActualText` replaces the text of its glyphs: the first one
/// takes it all, the others become empty.
enum Mark {
    Plain,
    ActualText(String),
}

struct Interpreter<'e, 'd> {
    fonts: &'e mut Extractor<'d>,
    area: PageArea,
    /// The graphics state stack, never empty.
    states: Vec<State>,
    marks: Vec<Mark>,
    form_depth: usize,
    text: PageText,
}

impl<'d> Interpreter<'_, 'd> {
    /// Runs a content stream; a damaged one is left out.
    fn run(&mut self, content: &[u8], resources: Option<&'d Dictionary>) {
        let Ok(content) = Content::decode(content) else {
            return;
        };
        for operation in &content.operations {
            self.execute(operation, resources);
        }
    }

    fn state(&mut self) -> &mut State {
        self.states
            .last_mut()
            .expect("the state stack is never empty")
    }

    fn execute(&mut self, operation: &Operation, resources: Option<&'d Dictionary>) {
        let operands = operation.operands.as_slice();
        match operation.operator.as_str() {
            "q" => {
                let state = self.state().clone();
                self.states.push(state);
            }
            "Q" if self.states.len() > 1 => {
                self.states.pop();
            }
            "cm" => {
                if let Some(matrix) = self.numbers(operands) {
                    let state = self.state();
                    state.ctm = Matrix(matrix).then(state.ctm);
                }
            }
            "Do" => self.draw_form(operands, resources),
            "Tf" => self.set_font(operands, resources),
            "BMC" | "BDC" => {
                let mark = marked_content(operands);
                self.marks.push(mark);
            }
            "EMC" => {
                self.marks.pop();
            }
            "Tj" => self.show_operand(operands.first()),
            "TJ" => self.show_adjusted(operands),
            "'" => {
                self.next_line();
                self.show_operand(operands.first());
            }
            "\"" => {
                if let Some([word_spacing, character_spacing]) = self.numbers(operands) {
                    let state = self.state();
                    state.word_spacing = word_spacing;
                    state.character_spacing = character_spacing;
                    self.next_line();
                    self.show_operand(operands.get(2));
                }
            }
            operator => self.update_text_state(operator, operands),
        }
    }

    fn update_text_state(&mut self, operator: &str, operands: &[Object]) {
        let number = self.numbers(operands).map(|[number]| number);
        let position = self.numbers(operands);
        let matrix = self.numbers(operands).map(Matrix);
        let state = self.state();
        match (operator, number) {
            ("BT", _) => state.text_matrices = Some((Matrix::IDENTITY, Matrix::IDENTITY)),
            ("ET", _) => state.text_matrices = None,
            ("Tc", Some(spacing)) => state.character_spacing = spacing,
            ("Tw", Some(spacing)) => state.word_spacing = spacing,
            ("Tz", Some(percentage)) => state.horizontal_scale = percentage / 100.0,
            ("TL", Some(leading)) => state.leading = leading,
            ("Ts", Some(rise)) => state.rise = rise,
            ("T*", _) => self.next_line(),
            ("Td" | "TD", _) => {
                if let Some([x, y]) = position {
                    if operator == "TD" {
                        state.leading = -y;
                    }
                    self.move_line(x, y);
                }
            }
            ("Tm", _) => {
                if let Some(matrix) = matrix {
                    state.text_matrices = Some((matrix, matrix));
                }
            }
            _ => {}
        }
    }

    fn numbers<const N: usize>(&self, operands: &[Object]) -> Option<[f32; N]> {
        objects::numbers(self.fonts.document, operands)
    }

    fn next_line(&mut self) {
        let leading = self.state().leading;
        self.move_line(0.0, -leading);
    }

    fn move_line(&mut self, x: f32, y: f32) {
        if let Some((text, line)) = &mut self.state().text_matrices {
            *line = Matrix::translation(x, y).then(*line);
            *text = *line;
        }
    }

    fn set_font(&mut self, operands: &[Object], resources: Option<&'d Dictionary>) {
        let [Object::Name(name), size, ..] = operands else {
            return;
        };
        let Ok(size) = size.as_float() else {
            return;
        };
        let dictionary = self
            .resource(resources, "Font", name)
            .and_then(|font| font.as_dict().ok());
        let font = dictionary.map(|dictionary| self.fonts.font(dictionary));
        let state = self.state();
        state.font_size = size;
        state.font = font;
    }

    fn resource(
        &self,
        resources: Option<&'d Dictionary>,
        category: &str,
        name: &[u8],
    ) -> Option<&'d Object> {
        let document = self.fonts.document;
        objects::dictionary(document, resources?, category)?
            .get_deref(name, document)
            .ok()
    }

    fn draw_form(&mut self, operands: &[Object], resources: Option<&'d Dictionary>) {
        let Some(Object::Name(name)) = operands.first() else {
            return;
        };
        let form = self
            .resource(resources, "XObject", name)
            .and_then(|object| object.as_stream().ok())
            .filter(|stream| {
                objects::name(self.fonts.document, &stream.dict, "Subtype") == Some("Form")
            });
        if let Some(form) = form
            && self.form_depth < MAX_FORM_DEPTH
        {
            self.form_depth += 1;
            self.run_form(form, resources);
            self.form_depth -= 1;
        }
    }

    fn run_form(&mut self, form: &'d Stream, resources: Option<&'d Dictionary>) {
        let document = self.fonts.document;
        let Ok(content) =
            form.decompressed_content_with_limit(lopdf::DEFAULT_MAX_DECOMPRESSED_SIZE)
        else {
            return;
        };
        let mut state = self.state().clone();
        if let Some(matrix) = objects::matrix(document, &form.dict, "Matrix") {
            state.ctm = matrix.then(state.ctm);
        }
        let outer_states = std::mem::replace(&mut self.states, vec![state]);
        let own_resources = objects::dictionary(document, &form.dict, "Resources");
        self.run(&content, own_resources.or(resources));
        self.states = outer_states;
    }

    fn show_operand(&mut self, operand: Option<&Object>) {
        if let Some(Object::String(bytes, _)) = operand {
            self.show(bytes);
        }
    }

    /// Shows the strings of an array; its numbers move the next string to the left.
    fn show_adjusted(&mut self, operands: &[Object]) {
        let Some(Object::Array(elements)) = operands.first() else {
            return;
        };
        for element in elements {
            if let Object::String(bytes, _) = element {
                self.show(bytes);
            } else if let Ok(adjustment) = element.as_float() {
                let state = self.state();
                let distance = -adjustment / 1000.0 * state.font_size * state.horizontal_scale;
                if let Some((text, _)) = &mut state.text_matrices {
                    text.advance(distance);
                }
            }
        }
    }

    fn show(&mut self, bytes: &[u8]) {
        let state = self.state().clone();
        let Some((mut text_matrix, line_matrix)) = state.text_matrices else {
            return;
        };
        let font = state.font.clone().unwrap_or_else(Font::fallback);
        let mut rest = bytes;
        while !rest.is_empty() {
            let (code, length) = font.read_code(rest);
            rest = &rest[length..];
            let width = font.width(code);
            self.show_glyph(&state, &font, code, text_matrix);
            let is_space = length == 1 && code == 32;
            let word_spacing = if is_space { state.word_spacing } else { 0.0 };
            text_matrix.advance(
                (width * state.font_size + state.character_spacing + word_spacing)
                    * state.horizontal_scale,
            );
        }
        self.state().text_matrices = Some((text_matrix, line_matrix));
    }

    fn show_glyph(&mut self, state: &State, font: &Font, code: u32, text_matrix: Matrix) {
        let Some(text) = font.text(code) else {
            return;
        };
        let size = state.font_size;
        let scale = state.horizontal_scale;
        let parameters = Matrix([size * scale, 0.0, 0.0, size, 0.0, state.rise]);
        let rendering = parameters.then(text_matrix).then(state.ctm);
        // The end leaves out the rise and the character and word spacing.
        let advance = Matrix::translation(font.width(code) * size * scale, 0.0);
        let end = advance.then(text_matrix).then(state.ctm);
        let area = self.area;
        let glyph_size = GlyphSize {
            end: (end.x() - area.left, end.y() - area.bottom),
            advance: end.x() - rendering.x(),
            height: (font.height * rendering.scale_y()).abs(),
            space_width: (font.space_width * rendering.scale_x()).abs(),
        };
        let placement = rendering.then(Matrix::translation(-area.left, -area.bottom));
        if let Some(Mark::ActualText(actual)) = self.marks.last_mut() {
            let glyph = Glyph::new(std::mem::take(actual), placement, glyph_size, area);
            self.text.add(glyph);
        } else {
            self.text
                .add_once(Glyph::new(text, placement, glyph_size, area));
        }
    }
}

fn marked_content(operands: &[Object]) -> Mark {
    operands
        .iter()
        .filter_map(|operand| operand.as_dict().ok())
        .find_map(|properties| decode_text_string(properties.get(b"ActualText").ok()?).ok())
        .map_or(Mark::Plain, |text| {
            Mark::ActualText(text.replace('\u{ad}', ""))
        })
}
