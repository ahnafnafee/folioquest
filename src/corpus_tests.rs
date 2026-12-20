//! Private local diagnostics. The JSON files contain full paper text.
//! Set FOLIO_TEST_DLL, then run the ignored corpus_pdfium test from the
//! repository. For parallel runs assign each process a disjoint shard.
use super::*;
use crate::{
    diagrams,
    model::{self, Journal},
};
use serde_json::{Value, json};
use std::fs;

fn sample(a: &Api, doc: Handle, n: usize) -> Result<(f64, f64, f64)> {
    let (p, w, h) = page(a, doc, n)?;
    let scale = 640. / w.max(h);
    let (x, y) = (
        (w * scale).round().max(1.) as i32,
        (h * scale).round().max(1.) as i32,
    );
    unsafe {
        let raw = (a.FPDFBitmap_Create)(x, y, 0);
        ensure!(!raw.is_null(), "No bitmap");
        let bitmap = Owned(raw, a.FPDFBitmap_Destroy);
        (a.FPDFBitmap_FillRect)(raw, 0, 0, x, y, 0xffffffff);
        (a.FPDF_RenderPageBitmap)(bitmap.0, p.0, 0, 0, x, y, 0, 1);
        let stride = (a.FPDFBitmap_GetStride)(raw);
        let addr = (a.FPDFBitmap_GetBuffer)(raw);
        ensure!(
            stride >= x * 4 && stride <= x * 4 + 4096 && !addr.is_null(),
            "Invalid buffer"
        );
        let mut ink = 0;
        for i in 0..y as usize {
            let buf = slice::from_raw_parts(addr.add(i * stride as usize), x as usize * 4);
            ink += buf
                .chunks_exact(4)
                .filter(|c| c[..3].iter().any(|&v| v < 235))
                .count();
        }
        Ok((w, h, ink as f64 / f64::from(x * y)))
    }
}

fn check(entry: &Value, out: &mut Value, dest: &Path) -> Result<bool> {
    use sha2::{Digest, Sha256};
    let data = fs::read(entry["path"].as_str().context("path")?)?;
    let digest = format!("{:x}", Sha256::digest(&data));
    ensure!(
        digest.eq_ignore_ascii_case(entry["sha256"].as_str().context("manifest sha256")?),
        "SHA-256 mismatch"
    );
    let version = blake3::hash(
        concat!(
            include_str!("corpus_tests.rs"),
            include_str!("model.rs"),
            include_str!("pdf.rs"),
            include_str!("diagrams.rs")
        )
        .as_bytes(),
    )
    .to_hex()
    .to_string();
    out["sha256"] = json!(digest);
    out["code"] = json!(version);
    if std::env::var_os("FOLIO_CORPUS_RESUME").is_some()
        && let Ok(bytes) = fs::read(dest)
        && let Ok(previous) = serde_json::from_slice::<Value>(&bytes)
        && previous["sha256"] == digest
        && previous["code"] == version
        && previous["error"].is_null()
        && previous["id"] == entry["id"]
        && previous["pages"]
            .as_array()
            .is_some_and(|ps| Some(ps.len() as u64) == entry["pages"].as_u64())
    {
        return Ok(false);
    }
    let raw = extract_with_layout(&data, "", true)?;
    let journal = Journal {
        layout: 1,
        ..Default::default()
    };
    let ps = model::parse(&raw, &journal);
    let diagrams = diagrams::index(&raw, &ps, &journal);
    let stats = with_doc(&data, "", |a, d, count| {
        Ok((0..count).map(|n| sample(a, d, n)).collect::<Vec<_>>())
    })?;
    let temp = tempfile::tempdir()?;
    let png = temp.path().join("crop.png");
    out["abstract_at"] = json!(model::abstract_start(&ps));
    let pages = out["pages"].as_array_mut().unwrap();
    let mut errors = 0;
    for (n, (text, stat)) in raw.iter().zip(stats).enumerate() {
        let mut warnings = vec![];
        let (w, h, ink) = match stat {
            Ok(v) => v,
            Err(_) => {
                errors += 1;
                warnings.push("render_error");
                (0., 0., 0.)
            }
        };
        let start = ps.partition_point(|p| p.page < n);
        let passages = ps[start..]
            .iter()
            .take_while(|p| p.page == n)
            .map(|p| json!({"text":p.text,"heading":p.heading,"blank":p.blank}))
            .collect::<Vec<_>>();
        let mut printed = Vec::new();
        for (offset, part) in ps[start..]
            .iter()
            .take_while(|p| p.page == n)
            .enumerate()
            .filter(|(_, p)| p.printed())
        {
            let (width, height) = if part.blank || diagrams.iter().any(|f| f.at == start + offset) {
                raster(&data, "", n, &png)?
            } else {
                render_passage(&data, "", n, &png, &part.text)?
            };
            ensure!(width > 0 && height > 0, "Empty original preview");
            if std::env::var("FOLIO_PRINT_CASES").is_ok_and(|ids| {
                ids.split(',')
                    .any(|v| v.parse::<u64>().ok() == entry["id"].as_u64())
            }) {
                let dir = Path::new("target/corpus/printed");
                fs::create_dir_all(dir)?;
                fs::copy(
                    &png,
                    dir.join(format!("{}-{}-{offset}.png", entry["id"], n + 1)),
                )?;
            }
            printed.push([width, height]);
        }
        let blank = text.trim().is_empty();
        if blank {
            warnings.push("no_text")
        } else if text.chars().filter(|c| !c.is_whitespace()).take(80).count() < 80 {
            warnings.push("sparse_text")
        }
        if ink == 0. {
            warnings.push("no_ink")
        } else if ink < 0.005 {
            warnings.push("sparse_ink")
        }
        if text.contains('�') {
            warnings.push("replacement_character")
        }
        if passages.is_empty() {
            warnings.push("missing_passage");
            errors += 1
        }
        let mut figures: Vec<Value> = vec![];
        for fig in diagrams.iter().filter(|f| f.page == n) {
            let repeated = figures.iter().filter(|f| f["at"] == fig.at).count();
            if repeated > 0 {
                warnings.push("shared_figure_anchor")
            }
            if !(start..start + passages.len()).contains(&fig.at) {
                warnings.push("invalid_figure_anchor");
                errors += 1
            }
            let (x, y, err) = match fig.render(&data, "", &png) {
                Ok((x, y)) => {
                    if std::env::var("FOLIO_CROP_CASES").is_ok_and(|ids| {
                        ids.split(',')
                            .any(|id| id.parse::<u64>().ok() == entry["id"].as_u64())
                    }) {
                        let dir = Path::new("target/corpus/crops");
                        fs::create_dir_all(dir)?;
                        let suffix = if repeated == 0 {
                            String::new()
                        } else {
                            format!("-{}", repeated + 1)
                        };
                        fs::copy(
                            &png,
                            dir.join(format!("{}-{}-{}{suffix}.png", entry["id"], n + 1, fig.at)),
                        )?;
                    }
                    (x, y, None)
                }
                Err(e) => {
                    errors += 1;
                    warnings.push("crop_error");
                    (0, 0, Some(e.to_string()))
                }
            };
            let fallback =
                h > 0. && y == ((1900. / w).min(3000. / h) * h).round().clamp(1., 3000.) as u32;
            if fallback {
                warnings.push("full_page_figure")
            }
            figures.push(json!({"label":fig.label,"caption":fig.caption,"at":fig.at,"w":x,"h":y,"fallback":fallback,"error":err}));
        }
        pages.push(json!({"page":n+1,"w":w,"h":h,"ink":ink,"blank":blank,"chars":text.chars().count(),"raw":text,"start":start,"passages":passages,"printed":printed,"diagrams":figures,"warnings":warnings}));
    }
    ensure!(errors == 0, "{errors} render or coverage errors");
    if let Some(expected) = entry["pages"].as_u64() {
        ensure!(expected as usize == pages.len(), "page count mismatch")
    }
    Ok(true)
}
#[test]
#[ignore = "Requires local target/corpus/manifest.json and FOLIO_TEST_DLL"]
fn corpus_pdfium() -> Result<()> {
    let root = Path::new("target/corpus");
    let manifest: Vec<Value> = serde_json::from_str(
        fs::read_to_string(root.join("manifest.json"))?.trim_start_matches('\u{feff}'),
    )?;
    let shard = |key: &str, default: usize| {
        std::env::var(key)
            .ok()
            .map(|v| v.parse().unwrap())
            .unwrap_or(default)
    };
    let count = shard("FOLIO_SHARDS", 1);
    let index = shard("FOLIO_SHARD", 0);
    ensure!(index < count && !manifest.is_empty());
    let dir = root.join("windows");
    fs::create_dir_all(&dir)?;
    let mut failures = 0;
    for entry in manifest {
        let id = entry["id"].as_u64().context("id")? as usize;
        if (id - 1) % count != index {
            continue;
        }
        let dest = dir.join(format!("{id}.json"));
        eprintln!("Checking {id}");
        let mut out = json!({"id":id,"error":null,"pages":[]});
        match check(&entry, &mut out, &dest) {
            Ok(false) => continue,
            Ok(true) => {}
            Err(e) => {
                out["error"] = json!(e.to_string());
                failures += 1
            }
        }
        let mut temp = tempfile::NamedTempFile::new_in(&dir)?;
        serde_json::to_writer(temp.as_file_mut(), &out)?;
        temp.persist(dest)?;
    }
    ensure!(failures == 0, "{failures} files failed");
    Ok(())
}

// Re-render targeted outliers and a deterministic sample from every paper
// with the same resolution and PNG encoding as the Windows original-page view.
#[test]
#[ignore = "Requires local target/corpus/inspect.json and FOLIO_TEST_DLL"]
fn corpus_original_pages() -> Result<()> {
    use sha2::{Digest, Sha256};
    let root = Path::new("target/corpus");
    let manifest: Vec<Value> = serde_json::from_slice(&fs::read(root.join("manifest.json"))?)?;
    let requests: std::collections::BTreeMap<usize, Vec<usize>> =
        serde_json::from_slice(&fs::read(root.join("inspect.json"))?)?;
    let dir = root.join("originals");
    fs::create_dir_all(&dir)?;
    let shards = std::env::var("FOLIO_SHARDS")
        .unwrap_or("1".into())
        .parse::<usize>()?;
    let shard = std::env::var("FOLIO_SHARD")
        .unwrap_or("0".into())
        .parse::<usize>()?;
    ensure!(shard < shards && !requests.is_empty());
    for entry in manifest {
        let id = entry["id"].as_u64().context("id")? as usize;
        let Some(pages) = requests.get(&id) else {
            continue;
        };
        if (id - 1) % shards != shard {
            continue;
        }
        let data = fs::read(entry["path"].as_str().context("path")?)?;
        ensure!(entry["sha256"] == format!("{:x}", Sha256::digest(&data)));
        for &page in pages {
            ensure!(page > 0);
            let dest = dir.join(format!("{id}-{page}.png"));
            let (w, h) = raster(&data, "", page - 1, &dest)?;
            ensure!(w > 0 && h > 0 && fs::metadata(dest)?.len() > 100);
        }
    }
    Ok(())
}
