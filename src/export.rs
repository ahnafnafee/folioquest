use crate::model::*;
use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use std::io::Write;
fn html(t: &str) -> String {
    t.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
pub fn export(
    file: &std::path::Path,
    name: &str,
    ps: &[Passage],
    s: &Settings,
    pdf: &[u8],
    j: &Journal,
) -> anyhow::Result<()> {
    let mut f = std::io::BufWriter::new(std::fs::File::create(file)?);
    let (_, bg, _, fg, muted, accent, _) = PALETTES[s.theme];
    let mut face = if FONTS[s.font] == "Google Sans" {
        format!(
            "/* {} */@font-face{{font-family:'Google Sans';src:url(data:font/ttf;base64,{}) format('truetype');font-weight:100 900}}",
            include_str!("../assets/Google-Sans-OFL.txt"),
            STANDARD.encode(include_bytes!("../assets/google-sans.ttf"))
        )
    } else {
        String::new()
    };
    face.push_str(&format!(
        "@font-face{{font-family:'Google Sans Mono';src:url(data:font/ttf;base64,{}) format('truetype')}}body h2{{font-family:'Google Sans Mono',monospace;font-weight:400}}",
        STANDARD.encode(include_bytes!("../assets/google-sans-mono.ttf"))
    ));
    write!(
        f,
        "<!doctype html><html lang=en><meta charset=utf-8><meta name=viewport content='width=device-width,initial-scale=1'><title>{}</title><style>{face}body{{background:#{bg:06x};color:#{fg:06x};font:{}px/{} {},sans-serif;max-width:{}px;margin:auto;padding:4vw;overflow-wrap:anywhere}}h1{{font-size:1.28em}}h2,button{{font:600 16px {ui_font},sans-serif;color:#{accent:06x}}}small,aside{{color:#{muted:06x};font-size:0.8em}}button{{padding:10px;border:1px solid currentColor;background:inherit;border-radius:9px;cursor:pointer}}p{{padding:.45em;border-left:3px solid transparent}}p:focus{{border-color:#{accent:06x};outline:none}}nav{{position:sticky;top:0;background:inherit;padding:10px 0}}@media print{{nav{{display:none}}body{{color:black;background:white;font-size:14pt}}h2,small,aside{{color:inherit}}h2{{break-after:avoid}}p{{break-inside:avoid}}}}</style><h1>{}</h1>",
        html(name),
        s.size,
        s.space as f32 / 10.,
        FONTS[s.font],
        s.width,
        html(name),
        ui_font = FONTS[s.font]
    )?;
    write!(
        f,
        r#"<nav><button onclick="step(-1)">Back</button> <button onclick="step(1)">Next</button> <button onclick="source()">Original PDF</button> <button onclick="print()">Print / PDF</button></nav><small>Reading copy · Original figures and layout are in the attached PDF. Check OCR and equations against it.</small>"#
    )?;
    let mut last = usize::MAX;
    for (n, p) in ps.iter().enumerate() {
        if last != p.page {
            last = p.page;
            write!(
                f,
                "<h2>Page {} {}</h2>",
                last + 1,
                if j.ocr.contains_key(&last) {
                    "· OCR"
                } else {
                    ""
                }
            )?
        }
        write!(
            f,
            "<p tabindex='0' data-page='{}'>{}</p>",
            p.page + 1,
            html(&p.text)
        )?;
        if let Some(note) = j.notes.get(&n) {
            write!(f, "<aside>Note · {}</aside>", html(note))?
        }
    }
    write!(f, "<script type='application/octet-stream' id=data>")?;
    {
        let mut w = base64::write::EncoderWriter::new(&mut f, &STANDARD);
        w.write_all(pdf)?;
        w.finish()?;
    }
    write!(f, "</script><script>let i={};", j.at)?;
    f.write_all(br#"let paras=Array.from(document.querySelectorAll('p')),url;
 function step(k){i=Math.max(0,Math.min(paras.length-1,i+k));paras[i].focus();paras[i].scrollIntoView({block:'center'})}
 paras.forEach((p,n)=>p.onfocus=()=>i=n);
 function source(){if(!url)url=URL.createObjectURL(new Blob([Uint8Array.from(atob(document.getElementById('data').textContent),x=>x.charCodeAt(0))],{type:'application/pdf'}));window.open(url+'#page='+paras[i].dataset.page,'_blank','noopener')}
 document.addEventListener('keydown',ev=>{if(['ArrowLeft','ArrowRight'].includes(ev.key))step(ev.key==='ArrowLeft'?-1:1)});step(0)</script></html>"#)?;
    f.flush()?;
    Ok(())
}
#[test]
fn escape() {
    assert_eq!(html("<script>"), "&lt;script&gt;")
}

#[test]
fn reading_copy_contains_source_and_escapes_paper() {
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("edition.html");
    let pdf = include_bytes!("../tests/layout.pdf");
    let mut j = Journal::default();
    j.notes.insert(0, "<my note>".into());
    let ps = parse(&["First page. <script>bad()</script>".into()], &j);
    export(&dest, "sample", &ps, &Settings::default(), pdf, &j).unwrap();
    let s = std::fs::read_to_string(dest).unwrap();
    assert!(s.contains(&STANDARD.encode(pdf)));
    assert!(s.contains("@font-face{font-family:'Google Sans'"));
    assert!(s.contains("@font-face{font-family:'Google Sans Mono'"));
    assert!(FONTS.contains(&"Verdana"));
    assert!(!s.contains("<script>bad()"));
    assert!(s.contains("&lt;my note&gt;"));
}

#[test]
fn printed_headings_and_notes_inherit_black_in_every_theme() {
    let temp = tempfile::tempdir().unwrap();
    let dest = temp.path().join("print.html");
    let mut journal = Journal::default();
    journal.notes.insert(0, "Remember this".into());
    let ps = parse(&["Example.".into()], &journal);
    for theme in 0..PALETTES.len() {
        let settings = Settings {
            theme,
            ..Default::default()
        };
        export(&dest, "Print", &ps, &settings, b"", &journal).unwrap();
        let page = std::fs::read_to_string(&dest).unwrap();
        let print = page
            .split_once("@media print")
            .unwrap()
            .1
            .split_once("</style>")
            .unwrap()
            .0;
        assert!(print.contains("body{color:black;background:white;"));
        assert!(print.contains("h2,small,aside{color:inherit}"));
    }
}
