use crate::ford::{Act, CINDER, Ford, GUIDE, HEROES, MENU};
use crate::gpu;
use glow::{Context, HasContext};
use gpu::*;
use std::{cell::RefCell, rc::Rc};
use wasm_bindgen::{JsCast, closure::Closure};
use web_sys::{HtmlCanvasElement, KeyboardEvent, MouseEvent};

const QUAD: &str = include_str!("quad.vert");
/// What both kinds of vertex shader share takes the place of a line in each.
fn stirred(source: &str) -> String {
    source.replace("FLUTTER", include_str!("flutter.glsl"))
}
/// The side of each champion's tile in the moving shadow map.
const SHADOW: i32 = 1280;
/// The buttons of the bestiary, and what the page calls each creature.
const BEASTS: [(&str, &str); crate::ford::BEASTS] = [
    ("wolf", "Wolf"),
    ("bandit", "Bandit"),
    ("clay", "Clay Guardian"),
    ("sleeper", "The Sleeper"),
    ("serpent", "River Serpent"),
];
/// Shows an element, or hides it.
fn show(e: &web_sys::Element, on: bool) {
    if on {
        e.remove_attribute("hidden")
    } else {
        e.set_attribute("hidden", "")
    }
    .unwrap();
}
/// Calls `f` whenever something happens to an element or the window.
fn on<E: wasm_bindgen::convert::FromWasmAbi + 'static>(
    target: &web_sys::EventTarget,
    name: &str,
    f: impl Fn(E) + 'static,
) {
    let f = Closure::<dyn Fn(E)>::new(f);
    target
        .add_event_listener_with_callback(name, f.as_ref().unchecked_ref())
        .unwrap();
    f.forget();
}
pub fn start() {
    console_error_panic_hook::set_once();
    let win = web_sys::window().unwrap();
    let doc = win.document().unwrap();
    let canvas: HtmlCanvasElement = doc.get_element_by_id("view").unwrap().dyn_into().unwrap();
    let status = doc.get_element_by_id("status").unwrap();
    let title = doc.get_element_by_id("title").unwrap();
    let enter = doc.get_element_by_id("enter").unwrap();
    // The download came through.
    if let Some(late) = doc.get_element_by_id("late") {
        late.remove();
    }
    let Some(ctx) = canvas.get_context("webgl2").unwrap() else {
        enter.set_text_content(Some("WebGL 2 is required."));
        return;
    };
    let ctx: web_sys::WebGl2RenderingContext = ctx.dyn_into().unwrap();
    if ctx
        .get_extension("EXT_color_buffer_float")
        .unwrap()
        .is_none()
    {
        enter.set_text_content(Some("Enable hardware acceleration for floating-point HDR."));
        return;
    }
    let g = Context::from_webgl2_context(ctx);
    let ford = match Ford::open(&win.location().hash().unwrap_or_default()) {
        Ok(ford) => Rc::new(ford),
        Err(e) => {
            web_sys::console::error_1(&e);
            enter.set_text_content(Some("The scene didn't load. Reload the page to try again."));
            return;
        }
    };
    let mut stage = Stage::load(&g, &ford);
    let mesh = &stirred(include_str!("mesh.vert"));
    let bake = program(&g, mesh, include_str!("sun.frag"));
    let shadow = program(&g, mesh, "#version 300 es\nvoid main(){}");
    let gather = program(&g, QUAD, include_str!("gather.frag"));
    let lit = program(
        &g,
        mesh,
        &include_str!("lit.frag").replace("FACES", include_str!("../../build/faces.glsl")),
    );
    let hair = program(
        &g,
        &stirred(include_str!("hair.vert")),
        &include_str!("lit.frag").replace("FACES", include_str!("../../build/faces.glsl")),
    );
    let magic = program(&g, include_str!("spells.vert"), include_str!("spells.frag"));
    let air = Air::new(&g);
    let mut corners = vec![];
    let sky = program(&g, QUAD, include_str!("sky.frag"));
    banks(&g);
    let mirror = program(&g, mesh, include_str!("river.frag"));
    let reflection = Target::new(&g, 512, 320, Surface::Hdr);
    bind(&g, 9, reflection.color.unwrap());
    let finish = program(&g, QUAD, include_str!("film.frag"));
    let sun = Target::new(&g, 3072, 3072, Surface::Sun);
    let moving = Target::new(&g, SHADOW * 3, SHADOW * 2, Surface::Depth);
    let probes = Target::new(&g, 128, 48 * 32, Surface::Hdr);
    let lights = ford.lights();
    unsafe {
        sun.begin(&g);
        g.enable(glow::DEPTH_TEST);
        g.use_program(Some(bake));
        matrix(&g, bake, "vp", &lights.sun);
        stage.render(&g, bake, Pass::Static);
        probes.begin(&g);
        g.disable(glow::DEPTH_TEST);
        bind(&g, 2, sun.depth);
        bind(&g, 3, sun.color.unwrap());
        bind(&g, 4, sun.normal.unwrap());
        g.use_program(Some(gather));
        matrix(&g, gather, "light", &lights.sun);
        matrix(&g, gather, "inverseLight", &lights.back);
        g.draw_arrays(glow::TRIANGLES, 0, 3);
        bind(&g, 5, probes.color.unwrap());
        g.use_program(Some(sky));
        matrix(&g, sky, "light", &lights.sun);
        for p in [lit, hair] {
            g.use_program(Some(p));
            matrix(&g, p, "light", &lights.sun);
            for (id, m) in lights.heroes.iter().enumerate() {
                matrix(&g, p, &format!("movingLight[{id}]"), m);
            }
        }
        bind(&g, 8, moving.depth);
    }
    if ford.panels() & CINDER != 0 {
        doc.get_element_by_id("cinder")
            .unwrap()
            .set_attribute("checked", "")
            .unwrap();
    }
    let guide = doc.get_element_by_id("help").unwrap();
    let heading = doc.query_selector("#help strong").unwrap().unwrap();
    let roster = doc.get_element_by_id("roster").unwrap();
    let jungle = doc.get_element_by_id("jungle").unwrap();
    let buttons = BEASTS.map(|(id, _)| doc.get_element_by_id(id).unwrap());
    enter.remove_attribute("disabled").unwrap();
    enter.set_text_content(Some("Enter Jade Ford"));
    jungle.remove_attribute("disabled").unwrap();
    {
        let (ford, doc) = (ford.clone(), doc.clone());
        on(&enter, "click", move |_: MouseEvent| {
            let cinder = doc.query_selector("#cinder:checked").unwrap().is_some();
            ford.act(
                if cinder {
                    Act::EnterCinder
                } else {
                    Act::EnterJade
                },
                "",
                0.,
                0.,
            );
        });
    }
    let act = |what, x: f32| {
        let ford = ford.clone();
        move || ford.act(what, "", x, 0.)
    };
    let den = act(Act::OpenDen, 0.);
    on(&jungle, "click", move |_: MouseEvent| {
        den();
    });
    for (i, button) in buttons.iter().enumerate() {
        let study = act(Act::Study, i as f32);
        on(button, "click", move |_: MouseEvent| {
            study();
        });
    }
    let lost = act(Act::KeysLost, 0.);
    on(&win, "blur", move |_: web_sys::Event| {
        lost();
    });
    for (name, what) in [("keydown", Act::KeyDown), ("keyup", Act::KeyUp)] {
        let ford = ford.clone();
        on(&win, name, move |e: KeyboardEvent| {
            if !e.repeat() && ford.act(what, &e.code(), 0., 0.) {
                e.prevent_default();
            }
        });
    }
    let (view, hide) = (canvas.clone(), act(Act::HideGuide, 0.));
    on(&canvas, "click", move |_: MouseEvent| {
        view.request_pointer_lock();
        hide();
    });
    {
        let (ford, doc) = (ford.clone(), doc.clone());
        on(&canvas, "mousemove", move |e: MouseEvent| {
            if doc.pointer_lock_element().is_some() || e.buttons() == 1 {
                ford.act(Act::Turn, "", e.movement_x() as f32, e.movement_y() as f32);
            }
        });
    }
    status.set_text_content(Some("J next creature  ·  Click to look  ·  WASD walk  ·  1–6 champions  ·  7 bridge  ·  0 river  ·  8 face  ·  9 full figure  ·  Space pause  ·  C crouch  ·  G bounce light  ·  H hide  ·  T title  ·  Esc release"));
    web_sys::console::info_1(&"Jade Ford is ready".into());
    let mut hdr = None::<Target>;
    let measure = win.location().search().unwrap_or_default() == "?fps";
    let mut start_ms = None;
    let mut frames = 0;
    // What the page shows now. At first that is both, as in index.html.
    let mut panels = MENU | GUIDE;
    let frame = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let next = frame.clone();
    *frame.borrow_mut() = Some(Closure::new(move |ms: f64| unsafe {
        let win = web_sys::window().unwrap();
        let next_frame = || {
            win.request_animation_frame(next.borrow().as_ref().unwrap().as_ref().unchecked_ref())
                .unwrap();
        };
        let wanted = ford.panels();
        if wanted != panels {
            show(&title, wanted & MENU != 0);
            guide
                .class_list()
                .toggle_with_force("hidden", wanted & GUIDE == 0)
                .unwrap();
            if wanted & MENU > panels & MENU {
                win.document().unwrap().exit_pointer_lock();
            }
            panels = wanted;
        }
        let scale = win
            .device_pixel_ratio()
            .min(1920. / canvas.client_width().max(1) as f64);
        let (wide, high) = (canvas.client_width().max(1), canvas.client_height().max(1));
        let Some(shot) = ford.frame(ms, wide as f32 / high as f32) else {
            start_ms = None;
            frames = 0;
            next_frame();
            return;
        };
        let scale = scale * shot.scale as f64;
        let w = (wide as f64 * scale).max(1.) as i32;
        let h = (high as f64 * scale).max(1.) as i32;
        let beast = Some(shot.beast as usize).filter(|&i| i < BEASTS.len());
        if stage.beast != beast {
            stage.beast = beast;
            show(&roster, beast.is_some());
            for (i, b) in buttons.iter().enumerate() {
                b.set_attribute(
                    "aria-pressed",
                    if Some(i) == beast { "true" } else { "false" },
                )
                .unwrap();
            }
            heading.set_text_content(Some(beast.map_or("Jade Ford", |i| BEASTS[i].1)));
            for p in [lit, hair] {
                g.use_program(Some(p));
                matrix(
                    &g,
                    p,
                    "movingLight[0]",
                    beast.map_or(&lights.heroes[0], |i| &lights.beasts[i]),
                );
                g.uniform_1_i32(
                    g.get_uniform_location(p, "bestiary").as_ref(),
                    beast.is_some().into(),
                );
            }
        }
        if hdr.is_none() || canvas.width() != w as u32 || canvas.height() != h as u32 {
            canvas.set_width(w as u32);
            canvas.set_height(h as u32);
            if let Some(t) = hdr.take() {
                t.delete(&g);
            }
            hdr = Some(Target::new(&g, w, h, Surface::Screen));
        }
        let target = hdr.as_ref().unwrap();
        if measure {
            let elapsed = ms - *start_ms.get_or_insert(ms);
            if elapsed >= 6000. {
                win.document().unwrap().set_title(&format!(
                    "{w}×{h} · {:.1} fps · {:.1} ms/frame",
                    frames as f64 * 1000. / elapsed,
                    elapsed / frames as f64
                ));
                frames = 0;
                start_ms = Some(ms);
            }
            frames += 1;
        }
        if shot.moved != 0 {
            stage.pose(&ford);
            g.enable(glow::DEPTH_TEST);
            g.use_program(Some(shadow));
            g.uniform_1_f32(
                g.get_uniform_location(shadow, "beat").as_ref(),
                shot.seconds,
            );
            for id in (0..HEROES).filter(|id| shot.tiles >> id & 1 == 1) {
                moving.tile(&g, id as i32, SHADOW);
                // Without the champions the other tiles stay clear.
                if beast.is_none() || id == 0 {
                    matrix(
                        &g,
                        shadow,
                        "vp",
                        beast.map_or(&lights.heroes[id], |i| &lights.beasts[i]),
                    );
                    stage.render(&g, shadow, Pass::Moving(id));
                }
            }
            g.disable(glow::DEPTH_TEST);
        }
        if shot.reflect != 0 {
            reflection.begin(&g);
            g.enable(glow::DEPTH_TEST);
            g.use_program(Some(mirror));
            matrix(&g, mirror, "vp", &shot.mirror);
            stage.render(
                &g,
                mirror,
                Pass::Reflection(&stage.seen(&ford, &shot.mirror)),
            );
            g.disable(glow::DEPTH_TEST);
        }
        target.begin(&g);
        let seen = stage.seen(&ford, &shot.view);
        ford.air(&mut corners);
        for p in [lit, sky, hair] {
            g.use_program(Some(p));
            g.uniform_3_f32_slice(g.get_uniform_location(p, "eye").as_ref(), &shot.eye);
            g.uniform_1_f32(
                g.get_uniform_location(p, "time").as_ref(),
                ms as f32 * 0.001,
            );
            if p == sky {
                g.uniform_1_f32(g.get_uniform_location(p, "bankView").as_ref(), shot.bank);
                matrix(&g, p, "inverseVP", &shot.back);
                // Sky and river are expensive. Shade only samples left clear by the solids.
                g.enable(glow::DEPTH_TEST);
                g.depth_func(glow::LEQUAL);
                g.draw_arrays(glow::TRIANGLES, 0, 3);
                g.depth_func(glow::LESS);
            } else {
                matrix(&g, p, "vp", &shot.view);
                g.uniform_1_f32(g.get_uniform_location(p, "beat").as_ref(), shot.seconds);
                g.uniform_1_f32(g.get_uniform_location(p, "gi").as_ref(), shot.bounce);
                g.uniform_3_f32_slice(g.get_uniform_location(p, "spellAt").as_ref(), &shot.places);
                g.uniform_3_f32_slice(g.get_uniform_location(p, "spellGlow").as_ref(), &shot.glows);
                g.enable(glow::DEPTH_TEST);
                let pixel = 2. * shot.open / h as f32;
                g.uniform_3_f32_slice(g.get_uniform_location(p, "lamp").as_ref(), &shot.lamp);
                g.uniform_2_f32(g.get_uniform_location(p, "pixel").as_ref(), pixel, pixel);
                stage.render(
                    &g,
                    p,
                    if p == hair {
                        Pass::Hair(&shot)
                    } else {
                        Pass::Lit(&shot, &seen)
                    },
                );
                g.disable(glow::DEPTH_TEST);
            }
        }
        g.enable(glow::DEPTH_TEST);
        g.use_program(Some(magic));
        matrix(&g, magic, "vp", &shot.view);
        g.uniform_3_f32_slice(g.get_uniform_location(magic, "eye").as_ref(), &shot.eye);
        g.uniform_1_f32(g.get_uniform_location(magic, "beat").as_ref(), shot.seconds);
        air.draw(&g, &corners);
        g.disable(glow::DEPTH_TEST);
        target.resolve(&g);
        g.bind_framebuffer(glow::FRAMEBUFFER, None);
        g.use_program(Some(finish));
        bind(&g, 6, target.color.unwrap());
        bind(&g, 7, target.depth);
        g.uniform_1_f32(
            g.get_uniform_location(finish, "exposure").as_ref(),
            shot.exposure,
        );
        g.draw_arrays(glow::TRIANGLES, 0, 3);
        next_frame();
    }));
    win.request_animation_frame(frame.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .unwrap();
}
