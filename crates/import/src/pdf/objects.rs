//! Lenient access to PDF objects: a missing or mistyped entry is `None`.

use lopdf::{Dictionary, Document, Object};

use super::matrix::Matrix;

/// How far to follow the parents of a page.
const MAX_PAGE_TREE_DEPTH: usize = 64;

pub(super) fn entry<'d>(
    document: &'d Document,
    dictionary: &'d Dictionary,
    key: &str,
) -> Option<&'d Object> {
    dictionary.get_deref(key.as_bytes(), document).ok()
}

pub(super) fn dictionary<'d>(
    document: &'d Document,
    parent: &'d Dictionary,
    key: &str,
) -> Option<&'d Dictionary> {
    entry(document, parent, key)?.as_dict().ok()
}

pub(super) fn name<'d>(
    document: &'d Document,
    dictionary: &'d Dictionary,
    key: &str,
) -> Option<&'d str> {
    std::str::from_utf8(entry(document, dictionary, key)?.as_name().ok()?).ok()
}

pub(super) fn number(document: &Document, dictionary: &Dictionary, key: &str) -> Option<f32> {
    entry(document, dictionary, key)?.as_float().ok()
}

pub(super) fn array<'d>(
    document: &'d Document,
    dictionary: &'d Dictionary,
    key: &str,
) -> Option<&'d [Object]> {
    entry(document, dictionary, key)?
        .as_array()
        .ok()
        .map(Vec::as_slice)
}

/// The decoded content of a stream.
pub(super) fn stream(document: &Document, dictionary: &Dictionary, key: &str) -> Option<Vec<u8>> {
    let stream = entry(document, dictionary, key)?.as_stream().ok()?;
    stream
        .decompressed_content_with_limit(lopdf::DEFAULT_MAX_DECOMPRESSED_SIZE)
        .ok()
}

/// The first `N` elements if all of them are numbers.
pub(super) fn numbers<const N: usize>(document: &Document, objects: &[Object]) -> Option<[f32; N]> {
    let mut values = [0.0; N];
    for (value, object) in values.iter_mut().zip(objects.get(..N)?) {
        *value = document.dereference(object).ok()?.1.as_float().ok()?;
    }
    Some(values)
}

pub(super) fn matrix(document: &Document, dictionary: &Dictionary, key: &str) -> Option<Matrix> {
    numbers(document, array(document, dictionary, key)?).map(Matrix)
}

/// A rectangle as left, bottom, right, top.
pub(super) fn rectangle(
    document: &Document,
    dictionary: &Dictionary,
    key: &str,
) -> Option<[f32; 4]> {
    let [x1, y1, x2, y2] = numbers(document, array(document, dictionary, key)?)?;
    Some([x1.min(x2), y1.min(y2), x1.max(x2), y1.max(y2)])
}

/// The dictionary (the page or one of its parents) that has the entry.
pub(super) fn page_node_with<'d>(
    document: &'d Document,
    page: &'d Dictionary,
    key: &str,
) -> Option<&'d Dictionary> {
    std::iter::successors(Some(page), |node| dictionary(document, node, "Parent"))
        .take(MAX_PAGE_TREE_DEPTH)
        .find(|node| node.has(key.as_bytes()))
}
