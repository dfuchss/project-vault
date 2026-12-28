# Third-party notices

Project Vault (licensed under the GNU GPL v3, see [`LICENSE.md`](LICENSE.md)) bundles or depends on
third-party components that carry their own licenses. The most notable is the on-device embedding
model, which is **redistributed** in the packaged app and therefore requires attribution.

## Bundled embedding model — `multilingual-e5-small`

Classification Tier 2 (semantic categorization) runs a bundled multilingual sentence-embedding model
on-device. It is fetched at build time and packaged into the app (not for Macs with an Intel processor).

- **Bundled build:** [`Xenova/multilingual-e5-small`](https://huggingface.co/Xenova/multilingual-e5-small)
  — quantized ONNX + tokenizer, converted by Xenova.
- **Original model:** [`intfloat/multilingual-e5-small`](https://huggingface.co/intfloat/multilingual-e5-small)
  — by Liang Wang, Nan Yang, Xiaolong Huang, Linjun Yang, Rangan Majumder, Furu Wei (Microsoft).
- **License:** MIT (both the original model and the ONNX conversion). The full text is in
  `EMBEDDING_MODEL_NOTICE.txt`, which the app shows below this text (About Project Vault,
  *Third-party notices*).

Citations:

> Wang et al., *Multilingual E5 Text Embeddings: A Technical Report*, arXiv:2402.05672, 2024.
>
> Wang et al., *Text Embeddings by Weakly-Supervised Contrastive Pre-training*, arXiv:2212.03533, 2022.

## Bundled font data

The Rust import (`crates/import/data`) contains data that PDF text extraction needs:

- **Adobe Glyph List** (`glyphlist.txt`) — BSD-3-Clause, © Adobe; license text in the file. The
  additions in `glyphlist_additional.txt` come from Apache PDFBox (Apache-2.0).
- **Widths of the PDF standard fonts** (`standard_fonts.txt`) — extracted from the Adobe Font Metrics,
  © Adobe; notice in the file.

## Key runtime libraries

These are used as dependencies and retain their own licenses:

- **ONNX Runtime** — runs the embedding model — MIT, © Microsoft Corporation
- **ort** — Rust bindings of ONNX Runtime — MIT or Apache-2.0
- **Hugging Face tokenizers** — tokenization for the model — Apache-2.0
- **SQLite** — the vault file — public domain
- **rusqlite** — Rust bindings of SQLite — MIT
- **lopdf** — PDF parsing — MIT
- **ttf-parser** — embedded fonts of PDFs — MIT or Apache-2.0
- **reqwest**, **rustls** — live prices over HTTPS — MIT or Apache-2.0
- **Tauri** — desktop app framework — MIT or Apache-2.0
- **Leptos** — user interface — MIT
- **Lucide** — icons — ISC
- **tauri-self-update** — updates of the app — MIT

Only in the former Kotlin app:

- **Apache PDFBox** — PDF text extraction — Apache-2.0
- **DJL HuggingFace tokenizers** (`ai.djl.huggingface:tokenizers`) — tokenization for the model — Apache-2.0
- **SQLDelight**, **sqlite-jdbc** — persistence — Apache-2.0
- **JetBrains Compose Multiplatform** — desktop UI — Apache-2.0
- **SLF4J** (`slf4j-simple`) — logging backend — MIT

See each project's distribution for the authoritative license text.
