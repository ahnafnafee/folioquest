//! Rune screens for the Android host. Android measures and paints text, controls
//! and bitmaps. Rune owns the element hierarchy, flex sizing and placement.
use jni::{
    JNIEnv,
    errors::Result,
    objects::{JObject, JString, JValue},
};
use rune_el::el::{El, col, row, text};
use rune_layout::{compute_leaf_layout, prelude::*};

fn label(key: &'static str, value: &str) -> El {
    text(value.to_owned()).key(key).w_full()
}

fn home(title: &str, progress: &str, paired: bool, d: f32) -> El {
    let mut stack = col().w_full().max_w(520. * d).gap(8. * d).py(8. * d);
    if title.is_empty() {
        stack = stack
            .child(label("heading", "Choose a paper"))
            .child(label("start", "Open a PDF"));
    } else {
        let card = col()
            .key("resume-card")
            .w_full()
            .padding(18. * d)
            .child(label("eyebrow", "Continue reading"))
            .child(label("title", title))
            .child(label("position", progress))
            .child(col().w_full().pt(8. * d).child(label("resume", "Resume")));
        stack = stack
            .child(card)
            .child(label("open", "Open a PDF"))
            .child(label("recent", "Recent papers"));
    }
    stack = stack.child(label("library", if paired { "PC library" } else { "Pair PC" }));
    if paired {
        stack = stack.child(label("disconnect", "Forget PC"));
    }
    col()
        .w_full()
        .items_center()
        .child(stack.child(label("preferences", "Settings")))
}

fn reading(progress: &str, body: &str, reference: &str, d: f32) -> El {
    let card = col()
        .key("passage-card")
        .padding(22. * d)
        .w_full()
        .child(label("counter", progress))
        .child(label("body", body));
    let mut stack = col().w_full().max_w(660. * d).gap(10. * d).child(card);
    if !reference.is_empty() {
        stack = stack.child(label("guide", &format!("View {reference}")));
    }
    col().w_full().items_center().child(stack)
}

fn nav(d: f32) -> El {
    row()
        .w_full()
        .gap(6. * d)
        .px(3. * d)
        .pt(10. * d)
        .child(text("Back").key("back").grow(1.).min_w(0.))
        .child(text("More").key("more").grow(1.).min_w(0.))
        .child(text("Next").key("next").grow(1.).min_w(0.))
}

fn tools(position: &str, mode: &str, can_return: bool, d: f32) -> El {
    let mut menu = col().key("menu").w_full().padding(12. * d).child(label(
        "menu-title",
        if mode == "page" {
            "Page and paper"
        } else {
            position
        },
    ));
    if mode != "page" && can_return {
        menu = menu.child(label("return-spot", "Return to my place"));
    }
    match mode {
        "page" => {
            return menu
                .child(label("original", "Original page"))
                .child(label("restart", "Reread page"));
        }
        "prose" | "part" => {
            menu = menu
                .child(label("explain", "Explain"))
                .child(label("recap", "Recap"))
                .child(if mode == "part" {
                    label("whole", "Full passage")
                } else {
                    label("parts", "Break it down")
                })
                .child(label("recall", "Recall this passage"))
                .child(label("section-rule", ""))
                .child(label("contents", "Contents"))
                .child(label("annotations", "Annotations"))
                .child(label("page", "Page view"))
                .child(label("settings", "Reading settings"));
        }
        "source" => {
            menu = menu
                .child(label("passage", "Read passage"))
                .child(label("restart", "Reread page"))
                .child(label("contents", "Contents"))
                .child(label("annotations", "Annotations"))
                .child(label("preferences", "Settings"));
        }
        _ => {
            menu = menu
                .child(label("contents", "Contents"))
                .child(label("annotations", "Annotations"))
                .child(label("preferences", "Settings"))
        }
    }
    menu.child(label("navigation-rule", ""))
        .child(label("home", "Home"))
        .child(label("pick", "Open PDF"))
}

fn settings(size: &str, d: f32) -> El {
    let current = size.parse::<u32>().unwrap_or(22);
    let mut menu = col()
        .key("menu")
        .padding(12. * d)
        .w_full()
        .child(label("menu-title", "Reading settings"))
        .child(label("models", "Models"))
        .child(label("theme", "Theme"))
        .child(label("font-size", &format!("Text size · {current} sp")));
    if current <= 34 {
        menu = menu.child(label("larger", "Larger text"));
    }
    if current >= 18 {
        menu = menu.child(label("smaller", "Smaller text"));
    }
    menu.child(label(
        "document",
        "Use Google Sans or select a font file such as Verdana from your phone.",
    ))
    .child(label("default-font", "Google Sans"))
    .child(label("custom-font", "Choose font file"))
}

fn pairing(d: f32) -> El {
    col()
        .w_full()
        .gap(10. * d)
        .child(label("heading", "Connect to your PC"))
        .child(label(
            "hint",
            "Scan the QR shown on your PC or paste the full pairing link, including # and the code.",
        ))
        .child(label("scan", "Scan QR"))
        .child(label("pair-link", "Pairing link"))
        .child(label("check-link", "Check link"))
}

fn recall(passage: &str, compared: bool, d: f32) -> El {
    let form = col()
        .w_full()
        .gap(10. * d)
        .child(label("menu-title", "What was the main idea?"))
        .child(label("answer", "Write it in your own words"));
    if compared {
        form.child(label("eyebrow", "Original passage"))
            .child(label("comparison", passage))
    } else {
        form.child(label("compare", "Compare with passage"))
    }
}

fn walk(el: &El, send: &mut impl FnMut(&str, &str) -> Result<()>) -> Result<()> {
    send(
        el.key_ref().unwrap_or(""),
        el.text.as_ref().map_or("", |spec| spec.content_str()),
    )?;
    for child in &el.children {
        walk(child, send)?;
    }
    Ok(())
}

// Assign Android children the same preorder index as walk(). Container slots
// are drawn first so rounded backgrounds sit underneath their text and buttons.
fn commit(
    el: &El,
    parent: usize,
    store: &mut LayoutStore,
    nodes: &mut Vec<(usize, SlotId)>,
) -> SlotId {
    let i = nodes.len();
    let mark = store.begin_children();
    let leaf = el.children.is_empty();
    nodes.push((parent, SlotId::default()));
    for child in &el.children {
        let id = commit(child, i, store, nodes);
        store.push_child(id);
    }
    let id = store
        .sync_node(
            (i + 1) as u64,
            i as u32,
            el.style.clone(),
            leaf.then_some((i + 1) as u64),
            false,
            mark,
            false,
        )
        .0;
    nodes[i].1 = id;
    id
}

fn layout(root: El, width: f32, mut measure: impl FnMut(usize, i32) -> i32) -> Vec<i32> {
    let mut store = LayoutStore::new();
    let mut nodes = Vec::new();
    store.begin_commit();
    let id = commit(&root.w(width), 0, &mut store, &mut nodes);
    store.finish_flatten();
    store.compute_layout(
        id,
        Size::new(AvailableSpace::Definite(width), AvailableSpace::MaxContent),
        |input, index, style| {
            compute_leaf_layout(input, style, |known, available| {
                let w = known
                    .width
                    .unwrap_or(match available.width {
                        AvailableSpace::Definite(w) => w,
                        _ => width,
                    })
                    .max(1.);
                let h = index.map_or(0, |i| measure(i, w.round() as i32));
                Size::new(w, h as f32)
            })
        },
    );
    let mut rects = vec![0; nodes.len() * 4];
    for (i, (parent, id)) in nodes.into_iter().enumerate() {
        let b = store.layout(id);
        let left = rects[parent * 4] + b.x.round() as i32;
        let top = rects[parent * 4 + 1] + b.y.round() as i32;
        rects[4 * i..4 * i + 4].copy_from_slice(&[
            left,
            top,
            left + b.w.round() as i32,
            top + b.h.round() as i32,
        ]);
    }
    rects
}

fn run(
    env: &mut JNIEnv,
    host: &JObject,
    scene: i32,
    d: f32,
    width: i32,
    strings: [JString; 3],
    flag: bool,
) -> Result<()> {
    let [a, b, c] = strings.map(|s| env.get_string(&s).map(String::from));
    let (a, b, c) = (a?, b?, c?);
    let tree = match scene {
        0 => home(&a, &b, flag, d),
        1 => reading(&a, &b, &c, d),
        2 => nav(d),
        3 => tools(&a, &b, flag, d),
        4 => col()
            .w_full()
            .child(label("source-label", &a))
            .child(label("source", "")),
        5 => settings(&a, d),
        6 => pairing(d),
        7 => recall(&a, flag, d),
        _ => unreachable!("Unknown Android Rune panel"),
    };
    if width == 0 {
        return walk(&tree, &mut |key, content| {
            let key = env.new_string(key)?;
            let content = env.new_string(content)?;
            env.call_method(
                host,
                "mount",
                "(Ljava/lang/String;Ljava/lang/String;)V",
                &[JValue::Object(&key), JValue::Object(&content)],
            )?;
            Ok(())
        });
    }
    place(env, host, tree, width)
}

// Dynamic controls (dialogs, lists, live text inputs) stay attached to the
// Android hierarchy. Each group supplies only intrinsic dimensions and flex
// parameters. Rune performs placement, alignment and remaining-space sizing.
fn stack(horizontal: bool, height: i32, minimum: i32, specs: &[i32]) -> El {
    let mut root = if horizontal {
        row().items_center()
    } else {
        col().center()
    };
    if height >= 0 {
        root = root.h(height as f32);
    }
    if minimum > 0 {
        root = root.min_h(minimum as f32);
    }
    for spec in specs.chunks_exact(4) {
        let [w, h, grow, margin] = [spec[0], spec[1], spec[2], spec[3]];
        let mut node = col().mt(margin as f32);
        if horizontal {
            if grow > 0 {
                node = node.grow(grow as f32).min_w(0.);
            } else {
                node = node.w(w.max(0) as f32);
            }
            if h >= 0 {
                node = node.h(h as f32);
            }
        } else {
            node = if w < 0 {
                node.w_full()
            } else {
                node.w(w as f32)
            };
            if grow > 0 && height >= 0 {
                node = node.grow(grow as f32).min_h(0.);
            } else if h >= 0 {
                node = node.h(h as f32);
            }
        }
        root.push_child(node);
    }
    root
}

fn place(env: &mut JNIEnv, host: &JObject, tree: El, width: i32) -> Result<()> {
    let mut failure = None;
    let rects = layout(tree, width as f32, |index, w| {
        if failure.is_some() {
            return 0;
        }
        match env
            .call_method(
                host,
                "measureLeaf",
                "(II)I",
                &[JValue::Int(index as i32), JValue::Int(w)],
            )
            .and_then(|v| v.i())
        {
            Ok(h) => h,
            Err(e) => {
                failure = Some(e);
                0
            }
        }
    });
    if let Some(err) = failure {
        return Err(err);
    }
    let bounds = env.new_int_array(rects.len() as i32)?;
    env.set_int_array_region(&bounds, 0, &rects)?;
    env.call_method(host, "place", "([I)V", &[JValue::Object(&bounds)])?;
    Ok(())
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_folioquest_reader_RuneStack_solve(
    mut env: JNIEnv,
    host: JObject,
    width: i32,
    height: i32,
    min_height: i32,
    horizontal: u8,
    specs: jni::objects::JIntArray,
) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Result<()> {
        let mut values = vec![0; env.get_array_length(&specs)? as usize];
        env.get_int_array_region(&specs, 0, &mut values)?;
        let tree = stack(horizontal != 0, height, min_height, &values);
        place(&mut env, &host, tree, width)
    }));
    if !matches!(result, Ok(Ok(()))) && !env.exception_check().unwrap_or(true) {
        let _ = env.throw_new(
            "java/lang/IllegalStateException",
            "Unable to lay out the Rune stack",
        );
    }
}

#[unsafe(no_mangle)]
pub extern "system" fn Java_app_folioquest_reader_RunePanel_render(
    mut env: JNIEnv,
    host: JObject,
    scene: i32,
    d: f32,
    width: i32,
    a: JString,
    b: JString,
    c: JString,
    flag: u8,
) {
    let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        run(&mut env, &host, scene, d, width, [a, b, c], flag != 0)
    }));
    if !matches!(result, Ok(Ok(()))) && !env.exception_check().unwrap_or(true) {
        let _ = env.throw_new(
            "java/lang/IllegalStateException",
            "Unable to lay out the Rune view",
        );
    }
}

// Return straight-alpha ARGB for Bitmap.setPixels, or null so the
// Android span can retain the original source on unsupported input.
#[unsafe(no_mangle)]
pub extern "system" fn Java_app_folioquest_reader_MathText_renderMath(
    mut env: JNIEnv,
    _class: jni::objects::JClass,
    latex: JString,
    size: i32,
    ink: i32,
) -> jni::sys::jintArray {
    let render = || -> Option<jni::sys::jintArray> {
        let source: String = env.get_string(&latex).ok()?.into();
        let formula = folioquest_math::render(&source, size as u32, ink as u32)?;
        let mut data = Vec::with_capacity(2 + formula.rgba.len() / 4);
        data.extend([formula.width as i32, formula.height as i32]);
        data.extend(
            formula
                .rgba
                .chunks_exact(4)
                .map(|p| i32::from_be_bytes([p[3], p[0], p[1], p[2]])),
        );
        let out = env.new_int_array(data.len() as i32).ok()?;
        env.set_int_array_region(&out, 0, &data).ok()?;
        Some(out.into_raw())
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(render))
        .ok()
        .flatten()
        .unwrap_or(std::ptr::null_mut())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(root: &El) -> Vec<String> {
        let mut result = vec![];
        walk(root, &mut |key, _| {
            result.push(key.to_owned());
            Ok(())
        })
        .unwrap();
        result
    }
    #[test]
    fn home_reflows_with_history_and_host_measurements() {
        assert!(keys(&settings("22", 1.)).contains(&"models".into()));
        let empty = home("", "", false, 1.);
        assert!(!keys(&empty).iter().any(|s| s == "resume"));
        let full = home("Long title", "Page 5", true, 1.);
        let nodes = keys(&full);
        let bounds = layout(
            full,
            640.,
            |i, _| if nodes[i] == "title" { 100 } else { 50 },
        );
        let rect = |key: &str| {
            let index = 4 * nodes.iter().position(|s| s == key).unwrap();
            &bounds[index..index + 4]
        };
        assert_eq!(rect("resume-card")[0], 60);
        assert_eq!(rect("title")[3] - rect("title")[1], 100);
        assert!(rect("resume")[3] <= rect("resume-card")[3]);
        assert!(rect("resume-card")[3] < rect("open")[1]);
        assert!(rect("preferences")[3] <= bounds[3]);
    }
    #[test]
    fn flexible_android_controls_receive_remaining_space() {
        let screen = stack(false, 700, 0, &[-1, 56, 0, 0, -1, 0, 1, 0, -1, -2, 0, 10]);
        let rects = layout(screen, 384., |_, _| 50);
        assert_eq!(rects[8..12], [0, 56, 384, 640]);
        assert_eq!(rects[12..16], [0, 650, 384, 700]);
        let bar = stack(true, -1, 0, &[0, -2, 1, 0, 50, 50, 0, 0]);
        let rects = layout(bar, 320., |_, _| 74);
        assert_eq!(rects[4..8], [0, 0, 270, 74]);
        assert_eq!(rects[8..12], [270, 12, 320, 62]);
    }
    #[test]
    fn navigation_has_three_equal_tap_targets() {
        let bar = nav(1.);
        assert_eq!(keys(&bar), ["", "back", "more", "next"]);
        let bounds = layout(bar, 318., |_, _| 50);
        assert_eq!(bounds[3], 60);
        assert_eq!(bounds[4..8], [3, 10, 103, 60]);
        assert_eq!(bounds[12..16], [215, 10, 315, 60]);
    }
    #[test]
    fn passage_and_tools_follow_context() {
        assert!(keys(&reading("Page 1", "Fig. 1", "Figure 1", 1.)).contains(&"guide".into()));
        for mode in ["part", "prose", "scan", "source"] {
            let nodes = keys(&tools("Page 1", mode, false, 1.));
            assert_eq!(
                &nodes[nodes.len() - 3..],
                ["navigation-rule", "home", "pick"]
            );
            assert!(!nodes.contains(&"document".into()));
            assert!(nodes.contains(&"contents".into()));
            assert!(nodes.contains(&"annotations".into()));
            assert!(!nodes.contains(&"return-spot".into()));
            assert!(keys(&tools("Page 2", mode, true, 1.)).contains(&"return-spot".into()));
            assert_eq!(
                nodes.contains(&"explain".into()),
                matches!(mode, "part" | "prose")
            );
            assert_eq!(
                nodes.contains(&"recap".into()),
                nodes.contains(&"explain".into())
            );
            assert_eq!(nodes.contains(&"whole".into()), mode == "part");
        }
    }
}
