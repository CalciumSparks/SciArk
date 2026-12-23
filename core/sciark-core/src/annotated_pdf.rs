//! `papers.annotatedPdf`: flatten the stored annotation layer into a copy of the PDF.
//!
//! The exported file is written to `<project>/exports/<paperId>-annotated.pdf` and the
//! stored attachment is never modified: the document is loaded, the annotation layer is
//! appended as one extra content stream per page (plus a page-local `/ExtGState` for the
//! translucency), and the result is published through a temporary file.
//!
//! Geometry: annotation coordinates are normalized to the *displayed* page box, origin
//! top-left (`0..1`). PDF user space has its origin bottom-left and its axes are rotated
//! by `/Rotate`, so every point goes through [`PageGeometry::map`]. `MediaBox`, `CropBox`,
//! `Rotate` and `Resources` are inheritable page-tree attributes and are resolved through
//! the `/Parent` chain.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

use lopdf::{Dictionary, Document, Object, ObjectId, Stream};

use crate::annotations::{AnnotationKind, NormRect, PaperAnnotation};
use crate::error::CoreError;
use crate::paths::display_path;

/// Default page box (US Letter) used when a page declares no usable box.
const DEFAULT_PAGE_BOX: [f64; 4] = [0.0, 0.0, 612.0, 792.0];
/// A page box with a smaller side than this is treated as missing.
const MIN_BOX_SIDE: f64 = 1.0;
/// Maximum `/Parent` hops while resolving an inherited page attribute.
const MAX_INHERITANCE_DEPTH: usize = 64;
/// Maximum reference hops while dereferencing one object.
const MAX_REFERENCE_DEPTH: usize = 32;
/// Floor for the ink line width, in points.
const MIN_INK_WIDTH: f64 = 0.2;
/// Ceiling for the ink line width, in points.
const MAX_INK_WIDTH: f64 = 12.0;
/// Lower bound of the flattened opacity range; matches the contract clamp.
const MIN_ALPHA: f64 = 0.05;
/// Sub-directory of the project that receives exports.
const EXPORT_DIR: &str = "exports";
/// Suffix appended to the paper id for the exported file.
const EXPORT_SUFFIX: &str = "-annotated.pdf";
/// Maximum number of characters of the paper id kept in the file name.
const MAX_FILE_STEM_CHARS: usize = 80;

/// `papers.annotatedPdf` params.
///
/// M3.4 adds the optional 1-based page subset and the note-marker toggle without
/// changing the meaning of the M3.3 fields.
#[derive(Debug, Clone, Default, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotatedPdfParams {
    #[serde(default)]
    pub project_id: String,
    #[serde(default)]
    pub paper_id: String,
    /// Optional 1-based page subset; the copy keeps exactly these pages, in this order.
    #[serde(default)]
    pub pages: Option<Vec<u32>>,
    /// Draw note markers too; `true` when omitted.
    #[serde(default)]
    pub include_notes: Option<bool>,
}

/// Flattening options for [`write_annotated_pdf`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnnotatedPdfOptions {
    /// 1-based subset of the source pages to keep, in output order.
    pub pages: Option<Vec<u32>>,
    /// Flatten note markers; `false` renders geometry only.
    pub include_notes: bool,
}

impl Default for AnnotatedPdfOptions {
    fn default() -> Self {
        Self {
            pages: None,
            include_notes: true,
        }
    }
}

/// Result of `papers.annotatedPdf`.
#[derive(Debug, Clone, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AnnotatedPdfResult {
    /// Absolute path of the exported copy.
    pub path: String,
    /// Number of pages in the copy.
    pub pages: usize,
    /// Number of annotations that were flattened into the copy.
    pub annotations: usize,
    /// 1-based source page numbers that made it into the copy, in output order.
    ///
    /// Empty when the whole document was exported (the contract's back-compat rule),
    /// so a client can tell a full export from a page subset.
    pub included_pages: Vec<u32>,
}

/// The page box and rotation needed to map normalized display coordinates into PDF user
/// space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PageGeometry {
    /// Lower-left x of the visible box.
    pub llx: f64,
    /// Lower-left y of the visible box.
    pub lly: f64,
    /// Upper-right x of the visible box.
    pub urx: f64,
    /// Upper-right y of the visible box.
    pub ury: f64,
    /// Effective clockwise rotation: `0`, `90`, `180` or `270`.
    pub rotate: i32,
}

impl PageGeometry {
    /// Build a geometry from the raw box and rotation of a page.
    ///
    /// A degenerate or non-finite box falls back to [`DEFAULT_PAGE_BOX`]; the rotation is
    /// normalized to the nearest quarter turn.
    pub fn new(bounds: [f64; 4], rotate: i64) -> Self {
        let bounds = if bounds.iter().all(|value| value.is_finite())
            && (bounds[2] - bounds[0]).abs() >= MIN_BOX_SIDE
            && (bounds[3] - bounds[1]).abs() >= MIN_BOX_SIDE
        {
            bounds
        } else {
            DEFAULT_PAGE_BOX
        };
        let llx = bounds[0].min(bounds[2]);
        let lly = bounds[1].min(bounds[3]);
        let urx = bounds[0].max(bounds[2]);
        let ury = bounds[1].max(bounds[3]);
        Self {
            llx,
            lly,
            urx,
            ury,
            rotate: normalize_rotation(rotate),
        }
    }

    /// Width of the box as displayed on screen.
    pub fn display_width(&self) -> f64 {
        if self.quarter_turned() {
            self.ury - self.lly
        } else {
            self.urx - self.llx
        }
    }

    /// Height of the box as displayed on screen.
    pub fn display_height(&self) -> f64 {
        if self.quarter_turned() {
            self.urx - self.llx
        } else {
            self.ury - self.lly
        }
    }

    /// Map a point of the displayed page (`u` right, `v` down, in points) into user space.
    pub fn map(&self, u: f64, v: f64) -> (f64, f64) {
        match self.rotate {
            90 => (self.llx + v, self.lly + u),
            180 => (self.urx - u, self.lly + v),
            270 => (self.urx - v, self.ury - u),
            _ => (self.llx + u, self.ury - v),
        }
    }

    /// Map a rectangle of the displayed page into user space as `(x, y, w, h)`.
    pub fn map_display_rect(&self, u: f64, v: f64, w: f64, h: f64) -> (f64, f64, f64, f64) {
        let corners = [
            self.map(u, v),
            self.map(u + w, v),
            self.map(u, v + h),
            self.map(u + w, v + h),
        ];
        let min_x = corners.iter().fold(f64::INFINITY, |acc, c| acc.min(c.0));
        let max_x = corners
            .iter()
            .fold(f64::NEG_INFINITY, |acc, c| acc.max(c.0));
        let min_y = corners.iter().fold(f64::INFINITY, |acc, c| acc.min(c.1));
        let max_y = corners
            .iter()
            .fold(f64::NEG_INFINITY, |acc, c| acc.max(c.1));
        (min_x, min_y, max_x - min_x, max_y - min_y)
    }

    /// Map a normalized page rectangle into user space as `(x, y, w, h)`.
    pub fn map_norm_rect(&self, rect: &NormRect) -> (f64, f64, f64, f64) {
        let width = self.display_width();
        let height = self.display_height();
        self.map_display_rect(
            rect.x * width,
            rect.y * height,
            rect.w * width,
            rect.h * height,
        )
    }

    fn quarter_turned(&self) -> bool {
        self.rotate == 90 || self.rotate == 270
    }
}

/// Flatten every annotation into a copy of `pdf_path` inside `project_dir`.
///
/// Annotations on pages that the document does not have are ignored; annotations of an
/// empty layer still produce a byte-identical copy. With a page subset the copy keeps only
/// those pages, in the requested order. The source file is only ever read.
pub fn write_annotated_pdf(
    pdf_path: &Path,
    project_dir: &Path,
    paper_id: &str,
    annotations: &[PaperAnnotation],
    options: &AnnotatedPdfOptions,
) -> Result<AnnotatedPdfResult, CoreError> {
    if !pdf_path.is_file() {
        return Err(CoreError::not_found(format!(
            "paper PDF not found: {}",
            display_path(pdf_path)
        )));
    }

    let mut document = Document::load(pdf_path)
        .map_err(|err| CoreError::internal(format!("cannot parse the stored PDF: {err}")))?;
    if document.is_encrypted() {
        return Err(CoreError::internal(format!(
            "cannot annotate an encrypted PDF: {paper_id}"
        )));
    }
    let page_ids = document.get_pages();
    let page_count = page_ids.len();
    if page_count == 0 {
        return Err(CoreError::internal(format!(
            "the stored PDF has no pages: {paper_id}"
        )));
    }

    // M3.4: optional 1-based subset, validated and de-duplicated in request order.
    let kept = select_pages(&page_ids, options.pages.as_deref())?;
    let full_document = match kept.as_ref() {
        None => true,
        Some(pages) => *pages == (1..=page_count as u32).collect::<Vec<u32>>(),
    };

    let mut layers: BTreeMap<u32, PageLayer> = BTreeMap::new();
    for annotation in annotations {
        let page = annotation.page;
        if page < 1 || page as usize > page_count {
            continue;
        }
        let page_number = page as u32;
        if let Some(pages) = kept.as_ref() {
            if !pages.contains(&page_number) {
                continue;
            }
        }
        let Some(&page_id) = page_ids.get(&page_number) else {
            continue;
        };
        let geometry = page_geometry(&document, page_id);
        layers
            .entry(page_number)
            .or_default()
            .push(&geometry, annotation, options.include_notes);
    }

    let drawn = layers.values().map(|layer| layer.drawn).sum::<usize>();
    let destination = export_target(project_dir, paper_id);
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| CoreError::storage(format!("cannot create export directory: {err}")))?;
    }
    let temporary = temporary_path(&destination);

    if drawn == 0 && full_document {
        // Nothing to flatten: a plain copy keeps the bytes (and the structure) intact.
        fs::copy(pdf_path, &temporary)
            .map_err(|err| CoreError::storage(format!("cannot copy the paper PDF: {err}")))?;
        publish(&temporary, &destination)?;
        return Ok(AnnotatedPdfResult {
            path: display_path(&destination),
            pages: page_count,
            annotations: 0,
            included_pages: Vec::new(),
        });
    }

    let mut included_pages: Vec<u32> = Vec::new();
    if let Some(pages) = kept.as_ref() {
        let removed: Vec<u32> = page_ids
            .keys()
            .copied()
            .filter(|number| !pages.contains(number))
            .collect();
        if !removed.is_empty() {
            document.delete_pages(&removed);
            document.prune_objects();
        }
        let ordered: Vec<ObjectId> = pages
            .iter()
            .filter_map(|number| page_ids.get(number).copied())
            .collect();
        reorder_pages(&mut document, &ordered);
    }

    // Page numbers restart at 1 in the copy, so layers are matched by their source id.
    let copy_pages = document.get_pages();
    let source_numbers: BTreeMap<ObjectId, u32> =
        page_ids.iter().map(|(number, id)| (*id, *number)).collect();
    for (&copy_number, page_id) in copy_pages.iter() {
        let source = source_numbers.get(page_id).copied().unwrap_or(copy_number);
        if !full_document {
            included_pages.push(source);
        }
        let Some(layer) = layers.get(&source) else {
            continue;
        };
        if layer.drawn == 0 {
            continue;
        }
        if let Err(err) = append_layer(&mut document, *page_id, layer) {
            let _ = fs::remove_file(&temporary);
            return Err(err);
        }
    }

    if let Err(err) = document.save(&temporary) {
        let _ = fs::remove_file(&temporary);
        return Err(CoreError::internal(format!(
            "cannot write the annotated PDF: {err}"
        )));
    }
    publish(&temporary, &destination)?;

    Ok(AnnotatedPdfResult {
        path: display_path(&destination),
        pages: copy_pages.len(),
        annotations: drawn,
        included_pages,
    })
}

/// Validate a requested 1-based page subset against the document's pages.
///
/// Out-of-range numbers are ignored, duplicates collapse and `None` means "the whole
/// document". An explicit but entirely unusable list is a parameter error rather than a
/// silent full export.
fn select_pages(
    page_ids: &BTreeMap<u32, ObjectId>,
    requested: Option<&[u32]>,
) -> Result<Option<Vec<u32>>, CoreError> {
    let Some(requested) = requested else {
        return Ok(None);
    };
    let mut kept: Vec<u32> = Vec::with_capacity(requested.len());
    for page in requested {
        if *page >= 1 && page_ids.contains_key(page) && !kept.contains(page) {
            kept.push(*page);
        }
    }
    if kept.is_empty() {
        return Err(CoreError::invalid_params(
            "params.pages must list at least one page number that the PDF has",
        ));
    }
    Ok(Some(kept))
}

/// Best-effort reorder of the page tree so the copy follows the requested order.
///
/// Returns `false` (leaving document order in place) when the kept pages do not share a
/// single direct `/Pages` parent, which is legal for nested page trees.
fn reorder_pages(document: &mut Document, ordered: &[ObjectId]) -> bool {
    let Some(&first) = ordered.first() else {
        return false;
    };
    let Some(parent) = page_parent(document, first) else {
        return false;
    };
    for page_id in ordered.iter().skip(1) {
        if page_parent(document, *page_id) != Some(parent) {
            return false;
        }
    }
    let Ok(tree) = document.get_dictionary(parent) else {
        return false;
    };
    let Ok(Object::Array(kids)) = tree.get(b"Kids") else {
        return false;
    };
    if kids.len() != ordered.len() {
        return false;
    }
    let mut seen: HashSet<ObjectId> = HashSet::new();
    for kid in kids {
        let Ok(id) = kid.as_reference() else {
            return false;
        };
        if !seen.insert(id) || !ordered.contains(&id) {
            return false;
        }
    }
    let reordered: Vec<Object> = ordered.iter().map(|id| Object::Reference(*id)).collect();
    let Ok(tree) = document.get_dictionary_mut(parent) else {
        return false;
    };
    tree.set("Kids", Object::Array(reordered));
    tree.set("Count", ordered.len() as i64);
    true
}

/// Direct `/Parent` of a page, when it is a plain page-tree reference.
fn page_parent(document: &Document, page_id: ObjectId) -> Option<ObjectId> {
    document
        .get_dictionary(page_id)
        .ok()?
        .get(b"Parent")
        .ok()?
        .as_reference()
        .ok()
}

/// One page's pending annotation layer.
#[derive(Debug, Default)]
struct PageLayer {
    body: String,
    opacities: Vec<f64>,
    drawn: usize,
}

impl PageLayer {
    /// Append one annotation; annotations without usable geometry are skipped.
    fn push(&mut self, geometry: &PageGeometry, annotation: &PaperAnnotation, include_notes: bool) {
        let Some(kind) = AnnotationKind::from_wire(&annotation.kind) else {
            return;
        };
        if kind == AnnotationKind::Note && !include_notes {
            // `includeNotes: false` renders geometry only.
            return;
        }
        let surface = if annotation.rect.is_some() {
            annotation.quads.clone()
        } else {
            Vec::new()
        };
        let color = parse_color(&annotation.color);
        let state = self.state_index(annotation.opacity.clamp(MIN_ALPHA, 1.0));
        let emitted = match kind {
            AnnotationKind::Ink => self.push_ink(geometry, annotation, state, color),
            AnnotationKind::Highlight => {
                let boxes = if surface.is_empty() {
                    annotation.rect.into_iter().collect()
                } else {
                    surface
                };
                self.push_fill(geometry, state, color, &boxes)
            }
            AnnotationKind::Rect => match annotation.rect {
                Some(rect) => self.push_fill(geometry, state, color, &[rect]),
                None => false,
            },
            AnnotationKind::Note => match annotation.rect {
                Some(rect) => self.push_note(geometry, state, color, &rect),
                None => false,
            },
        };
        if emitted {
            self.drawn += 1;
        }
    }

    fn state_index(&mut self, opacity: f64) -> usize {
        if let Some(index) = self
            .opacities
            .iter()
            .position(|existing| (existing - opacity).abs() < 1e-6)
        {
            return index;
        }
        self.opacities.push(opacity);
        self.opacities.len() - 1
    }

    fn push_fill(
        &mut self,
        geometry: &PageGeometry,
        state: usize,
        color: (f64, f64, f64),
        boxes: &[NormRect],
    ) -> bool {
        if boxes.is_empty() {
            return false;
        }
        let mut body = String::new();
        body.push_str("q\n");
        body.push_str(&format!("/SciArkGS{state} gs\n"));
        body.push_str(&format!(
            "{} {} {} rg\n",
            number(color.0),
            number(color.1),
            number(color.2)
        ));
        for rect in boxes {
            let (x, y, w, h) = geometry.map_norm_rect(rect);
            if w <= 0.0 || h <= 0.0 {
                continue;
            }
            body.push_str(&format!(
                "{} {} {} {} re\n",
                number(x),
                number(y),
                number(w),
                number(h)
            ));
        }
        body.push_str("f\nQ\n");
        self.body.push_str(&body);
        true
    }

    fn push_ink(
        &mut self,
        geometry: &PageGeometry,
        annotation: &PaperAnnotation,
        state: usize,
        color: (f64, f64, f64),
    ) -> bool {
        if annotation.points.len() < 2 {
            return false;
        }
        let width = (annotation.stroke_width * geometry.display_width())
            .clamp(MIN_INK_WIDTH, MAX_INK_WIDTH);
        let mut body = String::new();
        body.push_str("q\n");
        body.push_str(&format!("/SciArkGS{state} gs\n"));
        body.push_str(&format!(
            "{} {} {} RG\n",
            number(color.0),
            number(color.1),
            number(color.2)
        ));
        body.push_str(&format!("{} w\n1 J\n1 j\n", number(width)));
        for (index, point) in annotation.points.iter().enumerate() {
            let (x, y) = geometry.map(
                point.x * geometry.display_width(),
                point.y * geometry.display_height(),
            );
            body.push_str(&format!(
                "{} {} {}\n",
                number(x),
                number(y),
                if index == 0 { "m" } else { "l" }
            ));
        }
        body.push_str("S\nQ\n");
        self.body.push_str(&body);
        true
    }

    fn push_note(
        &mut self,
        geometry: &PageGeometry,
        state: usize,
        color: (f64, f64, f64),
        rect: &NormRect,
    ) -> bool {
        let width = geometry.display_width();
        let height = geometry.display_height();
        let size = (0.012 * width.min(height)).clamp(6.0, 18.0);
        let (x, y, w, h) = geometry.map_display_rect(rect.x * width, rect.y * height, size, size);
        let mut body = String::new();
        body.push_str("q\n");
        body.push_str(&format!("/SciArkGS{state} gs\n"));
        body.push_str(&format!(
            "{} {} {} rg\n",
            number(color.0),
            number(color.1),
            number(color.2)
        ));
        body.push_str(&format!(
            "{} {} {} {} re\n",
            number(x),
            number(y),
            number(w),
            number(h)
        ));
        body.push_str("f\nQ\n");
        self.body.push_str(&body);
        true
    }
}

/// Append the layer as one extra content stream plus the page-local `/ExtGState` entries.
fn append_layer(
    document: &mut Document,
    page_id: ObjectId,
    layer: &PageLayer,
) -> Result<(), CoreError> {
    let page = document
        .get_dictionary(page_id)
        .map_err(|err| CoreError::internal(format!("cannot read PDF page: {err}")))?
        .clone();

    // Merge our states into a *clone* of the page resources so shared parent resources
    // stay untouched.
    let mut resources = inherited(document, page_id, b"Resources")
        .and_then(|object| object.as_dict().ok().cloned())
        .unwrap_or_default();
    let mut states = resources
        .get(b"ExtGState")
        .ok()
        .and_then(|object| resolve(document, object))
        .and_then(|object| object.as_dict().ok().cloned())
        .unwrap_or_default();
    for (index, opacity) in layer.opacities.iter().enumerate() {
        let mut state = Dictionary::new();
        state.set("Type", Object::Name(b"ExtGState".to_vec()));
        state.set("ca", Object::Real(*opacity as f32));
        state.set("CA", Object::Real(*opacity as f32));
        states.set(format!("SciArkGS{index}"), Object::Dictionary(state));
    }
    resources.set("ExtGState", Object::Dictionary(states));

    let content = format!("q\n{}Q\n", layer.body);
    let mut stream_dict = Dictionary::new();
    stream_dict.set("Length", content.len() as i64);
    let stream_id = document.add_object(Object::Stream(Stream::new(
        stream_dict,
        content.into_bytes(),
    )));

    let mut contents = existing_contents(document, &page)?;
    contents.push(Object::Reference(stream_id));

    let target = document
        .get_object_mut(page_id)
        .map_err(|err| CoreError::internal(format!("cannot read PDF page: {err}")))?
        .as_dict_mut()
        .map_err(|err| CoreError::internal(format!("PDF page is not a dictionary: {err}")))?;
    target.set("Resources", Object::Dictionary(resources));
    target.set("Contents", Object::Array(contents));
    Ok(())
}

/// Collect the existing content streams of a page as indirect references, moving inline
/// streams (and inline arrays of streams) into the object list so the page can hold a
/// well-formed `/Contents` array.
fn existing_contents(document: &mut Document, page: &Dictionary) -> Result<Vec<Object>, CoreError> {
    let raw = page.get(b"Contents").ok().cloned();
    let mut contents = Vec::new();
    match raw {
        None | Some(Object::Null) => {}
        Some(Object::Reference(id)) => contents.push(Object::Reference(id)),
        Some(Object::Array(items)) => {
            for item in items {
                match item {
                    Object::Reference(id) => contents.push(Object::Reference(id)),
                    Object::Stream(stream) => {
                        let id = document.add_object(Object::Stream(stream));
                        contents.push(Object::Reference(id));
                    }
                    _ => {}
                }
            }
        }
        Some(Object::Stream(stream)) => {
            let id = document.add_object(Object::Stream(stream));
            contents.push(Object::Reference(id));
        }
        Some(_) => {}
    }
    Ok(contents)
}

/// Resolve the effective value of an inheritable page attribute through `/Parent`.
fn inherited(document: &Document, page_id: ObjectId, key: &[u8]) -> Option<Object> {
    let mut node = page_id;
    for _ in 0..MAX_INHERITANCE_DEPTH {
        let dictionary = document.get_dictionary(node).ok()?;
        if let Ok(value) = dictionary.get(key) {
            return resolve(document, value).cloned();
        }
        match dictionary.get(b"Parent").ok()? {
            Object::Reference(parent) => node = *parent,
            _ => return None,
        }
    }
    None
}

/// Follow reference chains until a direct object is reached.
fn resolve<'a>(document: &'a Document, mut object: &'a Object) -> Option<&'a Object> {
    for _ in 0..MAX_REFERENCE_DEPTH {
        match object {
            Object::Reference(id) => object = document.get_object(*id).ok()?,
            _ => return Some(object),
        }
    }
    None
}

/// Effective box and rotation of one page.
fn page_geometry(document: &Document, page_id: ObjectId) -> PageGeometry {
    let crop = inherited(document, page_id, b"CropBox").and_then(|object| box_bounds(&object));
    let media = inherited(document, page_id, b"MediaBox").and_then(|object| box_bounds(&object));
    let rotate = inherited(document, page_id, b"Rotate")
        .and_then(|object| object_i64(&object))
        .unwrap_or(0);
    PageGeometry::new(crop.or(media).unwrap_or(DEFAULT_PAGE_BOX), rotate)
}

fn box_bounds(object: &Object) -> Option<[f64; 4]> {
    let items = object.as_array().ok()?;
    Some([
        items.first()?.as_float().ok()? as f64,
        items.get(1)?.as_float().ok()? as f64,
        items.get(2)?.as_float().ok()? as f64,
        items.get(3)?.as_float().ok()? as f64,
    ])
}

fn object_i64(object: &Object) -> Option<i64> {
    match object {
        Object::Integer(value) => Some(*value),
        Object::Real(value) => Some(*value as i64),
        _ => None,
    }
}

fn normalize_rotation(rotate: i64) -> i32 {
    let normalized = rotate.rem_euclid(360);
    let quarters = (normalized as f64 / 90.0).round() as i64;
    ((quarters * 90).rem_euclid(360)) as i32
}

/// Parse `#rrggbb` into unit RGB channels, falling back to the default highlight color.
fn parse_color(value: &str) -> (f64, f64, f64) {
    let digits = value.trim().trim_start_matches('#');
    if digits.len() != 6 {
        return (0.95, 0.76, 0.31);
    }
    let channel = |range: std::ops::Range<usize>| -> f64 {
        u8::from_str_radix(&digits[range], 16).map_or(0.0, |value| value as f64 / 255.0)
    };
    (channel(0..2), channel(2..4), channel(4..6))
}

/// Format a PDF number without exponent notation and without trailing zeros.
fn number(value: f64) -> String {
    if !value.is_finite() {
        return String::from("0");
    }
    let mut text = format!("{value:.4}");
    if text.contains('.') {
        while text.ends_with('0') {
            text.pop();
        }
        if text.ends_with('.') {
            text.pop();
        }
    }
    if text.is_empty() || text == "-0" {
        return String::from("0");
    }
    text
}

/// `<project>/exports/<paperId>-annotated.pdf`.
fn export_target(project_dir: &Path, paper_id: &str) -> PathBuf {
    project_dir
        .join(EXPORT_DIR)
        .join(format!("{}{}", sanitized_stem(paper_id), EXPORT_SUFFIX))
}

fn sanitized_stem(paper_id: &str) -> String {
    let mut stem = String::new();
    for character in paper_id.chars() {
        if stem.chars().count() >= MAX_FILE_STEM_CHARS {
            break;
        }
        if character.is_ascii_alphanumeric() || character == '-' || character == '_' {
            stem.push(character);
        } else {
            stem.push('_');
        }
    }
    if stem.is_empty() {
        stem.push_str("paper");
    }
    stem
}

fn temporary_path(destination: &Path) -> PathBuf {
    let name = destination
        .file_name()
        .map(|value| value.to_string_lossy().to_string())
        .unwrap_or_else(|| String::from("annotated.pdf"));
    destination.with_file_name(format!("{name}.tmp"))
}

/// Replace any previous export atomically (Windows refuses to rename over a file).
fn publish(temporary: &Path, destination: &Path) -> Result<(), CoreError> {
    if destination.exists() {
        fs::remove_file(destination).map_err(|err| {
            CoreError::storage(format!("cannot replace the previous export: {err}"))
        })?;
    }
    fs::rename(temporary, destination)
        .map_err(|err| CoreError::storage(format!("cannot publish the annotated PDF: {err}")))
}

// ---------------------------------------------------------------------------
// Phase 5 (0.28.0): local PDF preflight (`papers.preflight`)
// ---------------------------------------------------------------------------

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// Boundary text returned by every preflight result.
pub const PREFLIGHT_BOUNDARY: &str = "本地 PDF 预检仅作提交前线索（页面尺寸、字体嵌入、链接、元数据），不替代出版方或 IEEE PDF eXpress 等官方检查。";

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreflightCheck {
    pub id: String,
    pub label: String,
    /// `pass`, `warn` or `fail`.
    pub status: String,
    pub detail: String,
}

#[derive(Debug, Clone, Default, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreflightMetadata {
    pub title: String,
    pub author: String,
    pub subject: String,
    pub creator: String,
    pub producer: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PreflightResult {
    pub schema: String,
    pub project_id: String,
    pub paper_id: String,
    pub file_name: String,
    pub bytes: u64,
    pub pages: usize,
    pub sha256: String,
    /// `ok`, `warning` or `failed`.
    pub status: String,
    pub checks: Vec<PreflightCheck>,
    pub metadata: PreflightMetadata,
    pub boundary: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PreflightParams {
    pub project_id: String,
    pub paper_id: String,
}

fn preflight_check(id: &str, label: &str, status: &str, detail: String) -> PreflightCheck {
    PreflightCheck {
        id: id.to_string(),
        label: label.to_string(),
        status: status.to_string(),
        detail,
    }
}

fn font_base_name(dict: &Dictionary, key: &[u8]) -> String {
    dict.get(b"BaseFont")
        .ok()
        .and_then(|object| object.as_name().ok())
        .map(|name| String::from_utf8_lossy(name).to_string())
        .unwrap_or_else(|| String::from_utf8_lossy(key).to_string())
}

/// True when the font dictionary (or its Type0 descendant) references an embedded font
/// program (`/FontFile`, `/FontFile2` or `/FontFile3`).
fn font_is_embedded(document: &Document, dict: &Dictionary) -> bool {
    let descriptor_embedded = |descriptor: &Dictionary| -> bool {
        descriptor.has(b"FontFile") || descriptor.has(b"FontFile2") || descriptor.has(b"FontFile3")
    };
    if let Ok(descriptor) = dict.get_deref(b"FontDescriptor", document) {
        if let Ok(descriptor) = descriptor.as_dict() {
            if descriptor_embedded(descriptor) {
                return true;
            }
        }
    }
    // Type0 composite fonts carry the descriptor on the first descendant.
    if let Ok(descendants) = dict.get(b"DescendantFonts") {
        let resolved = match descendants {
            Object::Reference(id) => document.get_object(*id).ok(),
            other => Some(other),
        };
        if let Some(Object::Array(items)) = resolved {
            for item in items {
                let descendant = match item {
                    Object::Reference(id) => document.get_dictionary(*id).ok(),
                    Object::Dictionary(child) => Some(child),
                    _ => None,
                };
                if let Some(child) = descendant {
                    if let Ok(descriptor) = child.get_deref(b"FontDescriptor", document) {
                        if let Ok(descriptor) = descriptor.as_dict() {
                            if descriptor_embedded(descriptor) {
                                return true;
                            }
                        }
                    }
                }
            }
        }
    }
    false
}

fn page_box(document: &Document, page_id: ObjectId) -> Option<[f64; 4]> {
    inherited(document, page_id, b"MediaBox")
        .and_then(|object| box_bounds(&object))
        .or_else(|| inherited(document, page_id, b"CropBox").and_then(|object| box_bounds(&object)))
}

fn is_common_page_size(width: f64, height: f64) -> bool {
    let near = |a: f64, b: f64| (a - b).abs() <= 5.0;
    let fits =
        |w: f64, h: f64| (near(width, w) && near(height, h)) || (near(width, h) && near(height, w));
    fits(595.0, 842.0) || fits(612.0, 792.0)
}

fn sha256_file(path: &Path) -> Result<String, CoreError> {
    let mut file = fs::File::open(path)
        .map_err(|err| CoreError::not_found(format!("cannot read PDF file: {err}")))?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 64 * 1024];
    loop {
        use std::io::Read;
        let read = file
            .read(&mut buffer)
            .map_err(|err| CoreError::not_found(format!("cannot read PDF file: {err}")))?;
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
    }
    Ok(format!("{:x}", hasher.finalize()))
}

/// Run the local preflight on one paper's stored PDF attachment.
///
/// A missing or unreadable attachment is `not_found`. A file that exists but cannot be
/// parsed as a PDF returns `Ok` with `status: "failed"` and a failed `pdf_loadable` check.
pub fn preflight_paper_pdf(
    conn: &rusqlite::Connection,
    data_dir: &Path,
    project_id: &str,
    paper_id: &str,
) -> Result<PreflightResult, CoreError> {
    let project_id = crate::drafts::validate_project_id(project_id)?;
    let paper_id = paper_id.trim().to_string();
    if paper_id.is_empty() {
        return Err(CoreError::invalid_params(
            "params.paperId must be a non-empty string",
        ));
    }
    let path = crate::papers::paper_pdf_path(conn, data_dir, &project_id, &paper_id)?;
    let metadata = fs::metadata(&path)
        .map_err(|_| CoreError::not_found("paper does not have a readable PDF attachment"))?;
    let bytes = metadata.len();
    if bytes > crate::papers::MAX_PDF_BYTES {
        return Err(CoreError::invalid_params(format!(
            "PDF file exceeds the {} MiB limit",
            crate::papers::MAX_PDF_BYTES / (1024 * 1024)
        )));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default()
        .to_string();
    let sha256 = sha256_file(&path)?;

    let document = match fs::read(&path)
        .map_err(|err| CoreError::not_found(format!("cannot read PDF file: {err}")))
        .and_then(|bytes| {
            Document::load_mem(&bytes)
                .map_err(|err| CoreError::internal(format!("cannot parse stored PDF: {err}")))
        }) {
        Ok(document) => document,
        Err(_) => {
            return Ok(PreflightResult {
                schema: crate::review::PREFLIGHT_SCHEMA.to_string(),
                project_id,
                paper_id,
                file_name,
                bytes,
                pages: 0,
                sha256,
                status: "failed".to_string(),
                checks: vec![preflight_check(
                    "pdf_loadable",
                    "PDF 可解析",
                    "fail",
                    "PDF 文件无法解析，可能已损坏或格式不正确。".to_string(),
                )],
                metadata: PreflightMetadata::default(),
                boundary: PREFLIGHT_BOUNDARY.to_string(),
            });
        }
    };

    let mut checks: Vec<PreflightCheck> = Vec::new();
    checks.push(preflight_check(
        "pdf_loadable",
        "PDF 可解析",
        "pass",
        "PDF 文件可被本地解析器读取。".to_string(),
    ));

    let page_ids = document.get_pages();
    let pages = page_ids.len();
    if pages > 0 {
        checks.push(preflight_check(
            "page_count",
            "页数",
            "pass",
            format!("共 {pages} 页。"),
        ));
    } else {
        checks.push(preflight_check(
            "page_count",
            "页数",
            "fail",
            "PDF 中未找到任何页面。".to_string(),
        ));
    }

    // Page sizes.
    let mut odd_sizes: Vec<String> = Vec::new();
    for (number, page_id) in &page_ids {
        if let Some([x1, y1, x2, y2]) = page_box(&document, *page_id) {
            let width = (x2 - x1).abs();
            let height = (y2 - y1).abs();
            if width >= MIN_BOX_SIDE
                && height >= MIN_BOX_SIDE
                && !is_common_page_size(width, height)
            {
                odd_sizes.push(format!("第 {number} 页 {:.0}×{:.0} pt", width, height));
            }
        }
    }
    if pages > 0 {
        if odd_sizes.is_empty() {
            checks.push(preflight_check(
                "page_size",
                "页面尺寸",
                "pass",
                format!("页面尺寸符合常见 A4/Letter（±5 pt），共 {pages} 页。"),
            ));
        } else {
            let listed = odd_sizes
                .iter()
                .take(5)
                .cloned()
                .collect::<Vec<_>>()
                .join("、");
            let more = if odd_sizes.len() > 5 { " 等" } else { "" };
            checks.push(preflight_check(
                "page_size",
                "页面尺寸",
                "warn",
                format!(
                    "{} 页的页面尺寸不属于常见 A4（595×842 pt）或 Letter（612×792 pt）：{listed}{more}。",
                    odd_sizes.len()
                ),
            ));
        }
    }

    // Fonts.
    let mut missing_fonts: Vec<String> = Vec::new();
    let mut font_total = 0usize;
    for page_id in page_ids.values() {
        let fonts = match document.get_page_fonts(*page_id) {
            Ok(fonts) => fonts,
            Err(_) => continue,
        };
        for (key, dict) in fonts {
            font_total += 1;
            if font_is_embedded(&document, dict) {
                continue;
            }
            let name = font_base_name(dict, &key);
            // Any font without a font program (including standard Type1 fonts such as
            // Helvetica) is reported, because the preflight cannot prove embedding.
            if !missing_fonts.iter().any(|existing| existing == &name) {
                missing_fonts.push(name);
            }
        }
    }
    if missing_fonts.is_empty() {
        checks.push(preflight_check(
            "embedded_fonts",
            "字体嵌入",
            "pass",
            if font_total == 0 {
                "未发现需要嵌入的字体。".to_string()
            } else {
                format!("{font_total} 个字体均已嵌入或属于标准字体。")
            },
        ));
    } else {
        let listed = missing_fonts
            .iter()
            .take(8)
            .cloned()
            .collect::<Vec<_>>()
            .join("、");
        let more = if missing_fonts.len() > 8 { " 等" } else { "" };
        checks.push(preflight_check(
            "embedded_fonts",
            "字体嵌入",
            "warn",
            format!("{} 个字体未嵌入：{listed}{more}。", missing_fonts.len()),
        ));
    }

    // Links.
    let mut link_count = 0usize;
    for page_id in page_ids.values() {
        if let Ok(annotations) = document.get_page_annotations(*page_id) {
            for annotation in annotations {
                let is_link = annotation
                    .get(b"Subtype")
                    .ok()
                    .and_then(|object| object.as_name().ok())
                    .is_some_and(|name| name == b"Link");
                if is_link {
                    link_count += 1;
                }
            }
        }
    }
    checks.push(preflight_check(
        "links",
        "链接与交叉引用",
        "pass",
        if link_count == 0 {
            "未发现外部链接。".to_string()
        } else {
            format!("包含 {link_count} 个链接注释。")
        },
    ));

    // Metadata.
    let info = document
        .trailer
        .get(b"Info")
        .ok()
        .and_then(|object| match object {
            Object::Reference(id) => document.get_dictionary(*id).ok(),
            Object::Dictionary(dict) => Some(dict),
            _ => None,
        });
    let read_text = |key: &[u8]| -> String {
        info.and_then(|dict| dict.get(key).ok())
            .and_then(|object| lopdf::decode_text_string(object).ok())
            .map(|text| text.trim().to_string())
            .unwrap_or_default()
    };
    let metadata = PreflightMetadata {
        title: read_text(b"Title"),
        author: read_text(b"Author"),
        subject: read_text(b"Subject"),
        creator: read_text(b"Creator"),
        producer: read_text(b"Producer"),
    };
    if metadata.title.is_empty() {
        checks.push(preflight_check(
            "metadata_title",
            "标题元数据",
            "warn",
            "PDF 元数据缺少标题（Title）。".to_string(),
        ));
    } else {
        checks.push(preflight_check(
            "metadata_title",
            "标题元数据",
            "pass",
            "PDF 元数据包含标题。".to_string(),
        ));
    }
    if metadata.author.is_empty() {
        checks.push(preflight_check(
            "metadata_author",
            "作者元数据",
            "warn",
            "PDF 元数据缺少作者（Author）。".to_string(),
        ));
    } else {
        checks.push(preflight_check(
            "metadata_author",
            "作者元数据",
            "pass",
            "PDF 元数据包含作者。".to_string(),
        ));
    }

    // Encryption.
    if document.is_encrypted() {
        checks.push(preflight_check(
            "encrypted",
            "加密状态",
            "warn",
            "PDF 已加密；预检仅检查结构，不绕过任何保护。".to_string(),
        ));
    } else {
        checks.push(preflight_check(
            "encrypted",
            "加密状态",
            "pass",
            "PDF 未加密。".to_string(),
        ));
    }

    let status = if checks.iter().any(|check| check.status == "fail") {
        "failed"
    } else if checks.iter().any(|check| check.status == "warn") {
        "warning"
    } else {
        "ok"
    };

    Ok(PreflightResult {
        schema: crate::review::PREFLIGHT_SCHEMA.to_string(),
        project_id,
        paper_id,
        file_name,
        bytes,
        pages,
        sha256,
        status: status.to_string(),
        checks,
        metadata,
        boundary: PREFLIGHT_BOUNDARY.to_string(),
    })
}

/// `papers.preflight`: local PDF preflight for one paper's stored attachment.
pub fn preflight(
    conn: &rusqlite::Connection,
    data_dir: &Path,
    params: PreflightParams,
) -> Result<PreflightResult, CoreError> {
    preflight_paper_pdf(conn, data_dir, &params.project_id, &params.paper_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(left: f64, right: f64) -> bool {
        (left - right).abs() < 1e-6
    }

    #[test]
    fn unrotated_page_maps_top_left_to_upper_corner() {
        let geometry = PageGeometry::new([0.0, 0.0, 612.0, 792.0], 0);
        assert!(close(geometry.display_width(), 612.0));
        assert!(close(geometry.display_height(), 792.0));
        let (x, y) = geometry.map(0.0, 0.0);
        assert!(close(x, 0.0) && close(y, 792.0), "got ({x}, {y})");
        let (x, y) = geometry.map(612.0, 792.0);
        assert!(close(x, 612.0) && close(y, 0.0), "got ({x}, {y})");
    }

    #[test]
    fn quarter_turns_swap_the_displayed_axes() {
        let geometry = PageGeometry::new([0.0, 0.0, 612.0, 792.0], 90);
        assert!(close(geometry.display_width(), 792.0));
        assert!(close(geometry.display_height(), 612.0));
        let (x, y) = geometry.map(0.0, 0.0);
        assert!(close(x, 0.0) && close(y, 0.0), "got ({x}, {y})");
        let (x, y) = geometry.map(792.0, 612.0);
        assert!(close(x, 612.0) && close(y, 792.0), "got ({x}, {y})");

        let geometry = PageGeometry::new([0.0, 0.0, 612.0, 792.0], 270);
        assert!(close(geometry.display_width(), 792.0));
        let (x, y) = geometry.map(0.0, 0.0);
        assert!(close(x, 612.0) && close(y, 792.0), "got ({x}, {y})");
    }

    #[test]
    fn half_turn_mirrors_both_axes() {
        let geometry = PageGeometry::new([0.0, 0.0, 612.0, 792.0], 180);
        let (x, y) = geometry.map(0.0, 0.0);
        assert!(close(x, 612.0) && close(y, 0.0), "got ({x}, {y})");
        let (x, y) = geometry.map(612.0, 792.0);
        assert!(close(x, 0.0) && close(y, 792.0), "got ({x}, {y})");
    }

    #[test]
    fn rotations_are_normalized_to_quarter_turns() {
        assert_eq!(normalize_rotation(0), 0);
        assert_eq!(normalize_rotation(-90), 270);
        assert_eq!(normalize_rotation(450), 90);
        assert_eq!(normalize_rotation(89), 90);
        assert_eq!(normalize_rotation(271), 270);
    }

    #[test]
    fn degenerate_boxes_fall_back_to_the_default_page() {
        let geometry = PageGeometry::new([10.0, 10.0, 10.0, 10.0], 0);
        assert!(close(geometry.display_width(), 612.0));
        assert!(close(geometry.display_height(), 792.0));
        let geometry = PageGeometry::new([f64::NAN, 0.0, 1.0, 1.0], 0);
        assert!(close(geometry.display_width(), 612.0));
    }

    #[test]
    fn normalized_rects_map_into_user_space() {
        let geometry = PageGeometry::new([0.0, 0.0, 612.0, 792.0], 0);
        let rect = NormRect {
            x: 0.1,
            y: 0.2,
            w: 0.3,
            h: 0.1,
        };
        let (x, y, w, h) = geometry.map_norm_rect(&rect);
        assert!(close(x, 61.2) && close(w, 183.6), "x={x} w={w}");
        assert!(close(y, 554.4) && close(h, 79.2), "y={y} h={h}");
    }

    #[test]
    fn colors_parse_to_unit_channels() {
        assert_eq!(parse_color("#ff8000"), (1.0, 128.0 / 255.0, 0.0));
        assert_eq!(parse_color("#FF8000"), parse_color("#ff8000"));
        let fallback = parse_color("not-a-color");
        assert!(close(fallback.0, 0.95));
    }

    #[test]
    fn numbers_never_use_exponents_or_trailing_zeros() {
        assert_eq!(number(0.0), "0");
        assert_eq!(number(-0.0), "0");
        assert_eq!(number(1.5), "1.5");
        assert_eq!(number(612.0), "612");
        assert_eq!(number(0.00001), "0");
        assert_eq!(number(f64::NAN), "0");
    }

    #[test]
    fn file_names_are_safe_on_every_platform() {
        assert_eq!(sanitized_stem("abc-123"), "abc-123");
        assert_eq!(sanitized_stem("a/b\\c:d"), "a_b_c_d");
        assert_eq!(sanitized_stem(""), "paper");
        assert_eq!(
            sanitized_stem(&"x".repeat(200)).chars().count(),
            MAX_FILE_STEM_CHARS
        );
        let target = export_target(Path::new("/tmp/project"), "p1");
        assert!(target.ends_with("exports/p1-annotated.pdf"));
    }
}
