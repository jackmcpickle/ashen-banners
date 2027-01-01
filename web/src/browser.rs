use crate::camera::{BEASTS, Camera};
use crate::gpu;
use glam::{Mat4, Vec3};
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
/// The closer looks at a champion that keys 8 and 9 give.
#[derive(Clone, Copy)]
enum View {
    Face,
    Full,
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
    let mut stage = Stage::load(&g);
    let mesh = &stirred(include_str!("mesh.vert"));
    let bake = program(&g, mesh, include_str!("sun.frag"));
    let shadow = program(&g, mesh, "#version 300 es\nvoid main(){}");
    let gather = program(&g, QUAD, include_str!("gather.frag"));
    let lit = program(&g, mesh, include_str!("lit.frag"));
    let hair = program(
        &g,
        &stirred(include_str!("hair.vert")),
        include_str!("lit.frag"),
    );
    let magic = program(&g, include_str!("spells.vert"), include_str!("spells.frag"));
    let air = Air::new(&g);
    let mut spells = crate::spells::Spells::default();
    let sky = program(&g, QUAD, include_str!("sky.frag"));
    banks(&g);
    let mirror = program(&g, mesh, include_str!("river.frag"));
    let reflection = Target::new(&g, 512, 320, Surface::Hdr);
    bind(&g, 9, reflection.color.unwrap());
    let mut reflected = None;
    let finish = program(&g, QUAD, include_str!("film.frag"));
    let sun = Target::new(&g, 3072, 3072, Surface::Sun);
    let moving = Target::new(&g, SHADOW * 3, SHADOW * 2, Surface::Depth);
    let probes = Target::new(&g, 128, 48 * 32, Surface::Hdr);
    let dir = Vec3::new(-0.68, 0.62, 0.52).normalize();
    let light = Mat4::orthographic_rh_gl(-14., 14., -14., 14., 1., 61.)
        * Mat4::look_at_rh(dir * 31., Vec3::ZERO, Vec3::Y);
    let moving_light: Vec<Mat4> = (0..HEROES)
        .map(|id| {
            let centre = Vec3::new(
                (id / 2) as f32 * 5. - 5.,
                if id / 2 == 1 { 2.1 } else { 1.65 },
                if id.is_multiple_of(2) { -1.54 } else { 1.54 },
            );
            Mat4::orthographic_rh_gl(-2.25, 2.25, -2.25, 2.25, 0.1, 12.1)
                * Mat4::look_at_rh(centre + dir * 6., centre, Vec3::Y)
        })
        .collect();
    unsafe {
        sun.begin(&g);
        g.enable(glow::DEPTH_TEST);
        g.use_program(Some(bake));
        matrix(&g, bake, "vp", light);
        stage.render(&g, bake, Pass::Static);
        probes.begin(&g);
        g.disable(glow::DEPTH_TEST);
        bind(&g, 2, sun.depth);
        bind(&g, 3, sun.color.unwrap());
        bind(&g, 4, sun.normal.unwrap());
        g.use_program(Some(gather));
        matrix(&g, gather, "light", light);
        matrix(&g, gather, "inverseLight", light.inverse());
        g.draw_arrays(glow::TRIANGLES, 0, 3);
        bind(&g, 5, probes.color.unwrap());
        g.use_program(Some(sky));
        matrix(&g, sky, "light", light);
        for p in [lit, hair] {
            g.use_program(Some(p));
            matrix(&g, p, "light", light);
            for (id, m) in moving_light.iter().enumerate() {
                matrix(&g, p, &format!("movingLight[{id}]"), *m);
            }
        }
        bind(&g, 8, moving.depth);
    }
    let input = Rc::new(RefCell::new(Camera::default()));
    let hash = win.location().hash().unwrap_or_default();
    let (hash, instant) = hash
        .split_once('@')
        .map_or((hash.as_str(), None), |(name, t)| {
            (
                name,
                t.parse::<f32>()
                    .ok()
                    .filter(|t| (0.0..stage.motion[0].duration()).contains(t)),
            )
        });
    input.borrow_mut().paused = instant.is_some();
    let names = [
        "#wei", "#luo", "#bao", "#shen", "#han", "#gu", "#bridge", "#river",
    ];
    let (name, close) = match hash {
        "#portrait" => ("#wei", Some(View::Face)),
        "#drill" => ("#wei", Some(View::Full)),
        _ => match hash.split_once('-') {
            Some((name, "face")) => (name, Some(View::Face)),
            Some((name, "full")) => (name, Some(View::Full)),
            _ => (hash, None),
        },
    };
    let mut wanted = None;
    let menu = Rc::new(std::cell::Cell::new(true));
    if hash == "#cinder" {
        doc.get_element_by_id("cinder")
            .unwrap()
            .set_attribute("checked", "")
            .unwrap();
    }
    if let Some(index) = names.iter().position(|n| *n == name) {
        menu.set(false);
        title.set_attribute("hidden", "").unwrap();
        input.borrow_mut().focus(index);
        wanted = close.filter(|_| index < HEROES);
        let _ = doc
            .get_element_by_id("help")
            .unwrap()
            .class_list()
            .add_1("hidden");
    }
    if let Some(id) = BEASTS
        .iter()
        .position(|n| Some(*n) == name.strip_prefix('#'))
    {
        input.borrow_mut().jungle = Some(id);
        wanted = Some(close.unwrap_or(View::Full));
        menu.set(false);
        title.set_attribute("hidden", "").unwrap();
        doc.get_element_by_id("help")
            .unwrap()
            .class_list()
            .add_1("hidden")
            .unwrap();
    }
    let wanted = Rc::new(std::cell::Cell::new(wanted));
    enter.remove_attribute("disabled").unwrap();
    enter.set_text_content(Some("Enter Jade Ford"));
    {
        let (menu, input, title, doc, wanted) = (
            menu.clone(),
            input.clone(),
            title.clone(),
            doc.clone(),
            wanted.clone(),
        );
        let begin = Closure::<dyn Fn()>::new(move || {
            let cinder = doc.query_selector("#cinder:checked").unwrap().is_some();
            input.borrow_mut().enter(cinder);
            wanted.set(None);
            title.set_attribute("hidden", "").unwrap();
            doc.get_element_by_id("help")
                .unwrap()
                .class_list()
                .remove_1("hidden")
                .unwrap();
            menu.set(false);
        });
        enter
            .add_event_listener_with_callback("click", begin.as_ref().unchecked_ref())
            .unwrap();
        begin.forget();
    }
    {
        let (menu, input, title, wanted) =
            (menu.clone(), input.clone(), title.clone(), wanted.clone());
        let jungle = doc.get_element_by_id("jungle").unwrap();
        let guide = doc.get_element_by_id("help").unwrap();
        jungle.remove_attribute("disabled").unwrap();
        let show = Closure::<dyn Fn()>::new(move || {
            let mut cam = input.borrow_mut();
            *cam = Camera::default();
            cam.jungle = Some(0);
            wanted.set(Some(View::Full));
            title.set_attribute("hidden", "").unwrap();
            guide.class_list().remove_1("hidden").unwrap();
            menu.set(false);
        });
        jungle
            .add_event_listener_with_callback("click", show.as_ref().unchecked_ref())
            .unwrap();
        show.forget();
    }
    for name in ["keydown", "keyup"] {
        let (menu, title, doc) = (menu.clone(), title.clone(), doc.clone());
        let input = input.clone();
        let wanted = wanted.clone();
        let help = doc.get_element_by_id("help").unwrap();
        let cb = Closure::<dyn Fn(KeyboardEvent)>::new(move |e: KeyboardEvent| {
            if menu.get() {
                return;
            }
            let mut cam = input.borrow_mut();
            let key = e.code();
            if name == "keyup" {
                cam.keys.remove(&key);
                return;
            }
            if e.repeat() {
                return;
            }
            if key == "KeyT" {
                cam.keys.clear();
                doc.exit_pointer_lock();
                menu.set(true);
                title.remove_attribute("hidden").unwrap();
                return;
            }
            if key == "Space" {
                e.prevent_default();
                cam.paused = !cam.paused;
            }
            if key == "Digit0" {
                wanted.set(None);
                cam.focus(7);
            }
            if key == "KeyJ" {
                cam.jungle = Some(cam.jungle.map_or(0, |i| (i + 1) % BEASTS.len()));
                wanted.set(Some(View::Full));
            }
            if key == "KeyH" {
                let _ = help.class_list().toggle("hidden");
            }
            if key == "KeyG" {
                cam.gi = !cam.gi;
            }
            if let Some(i) = key
                .strip_prefix("Digit")
                .and_then(|s| s.parse::<usize>().ok())
                .filter(|n| (1..=9).contains(n))
            {
                match i {
                    8 => wanted.set(Some(View::Face)),
                    9 => wanted.set(Some(View::Full)),
                    _ => {
                        wanted.set(None);
                        cam.focus(i - 1);
                    }
                }
            }
            cam.keys.insert(key);
        });
        win.add_event_listener_with_callback(name, cb.as_ref().unchecked_ref())
            .unwrap();
        cb.forget();
    }
    let roster = doc.get_element_by_id("roster").unwrap();
    let mut buttons = Vec::new();
    for (id, key) in BEASTS.iter().enumerate() {
        let button = doc.get_element_by_id(key).unwrap();
        let (input, wanted) = (input.clone(), wanted.clone());
        let pick = Closure::<dyn Fn()>::new(move || {
            input.borrow_mut().jungle = Some(id);
            wanted.set(Some(View::Full));
        });
        button
            .add_event_listener_with_callback("click", pick.as_ref().unchecked_ref())
            .unwrap();
        pick.forget();
        buttons.push(button);
    }
    let reset = input.clone();
    let blur = Closure::<dyn Fn()>::new(move || reset.borrow_mut().keys.clear());
    win.add_event_listener_with_callback("blur", blur.as_ref().unchecked_ref())
        .unwrap();
    blur.forget();
    let view = canvas.clone();
    let help = doc.get_element_by_id("help").unwrap();
    let click = Closure::<dyn Fn()>::new(move || {
        view.request_pointer_lock();
        let _ = help.class_list().add_1("hidden");
    });
    canvas.set_onclick(Some(click.as_ref().unchecked_ref()));
    click.forget();
    let heading = doc.query_selector("#help strong").unwrap().unwrap();
    let mouse = input.clone();
    let following = wanted.clone();
    let motion = Closure::<dyn Fn(MouseEvent)>::new(move |e: MouseEvent| {
        if doc.pointer_lock_element().is_some() || e.buttons() == 1 {
            following.set(None);
            let mut cam = mouse.borrow_mut();
            cam.yaw += e.movement_x() as f32 * 0.002;
            cam.pitch = (cam.pitch - e.movement_y() as f32 * 0.002).clamp(-1.52, 1.52);
        }
    });
    canvas.set_onmousemove(Some(motion.as_ref().unchecked_ref()));
    motion.forget();
    status.set_text_content(Some("J next creature  ·  Click to look  ·  WASD walk  ·  1–6 champions  ·  7 bridge  ·  0 river  ·  8 face  ·  9 full figure  ·  Space pause  ·  C crouch  ·  G bounce light  ·  H hide  ·  T title  ·  Esc release"));
    web_sys::console::info_1(&"Jade Ford is ready".into());
    let mut hdr = None::<Target>;
    let mut prev = 0.;
    let measure = win.location().search().unwrap_or_default() == "?fps";
    let mut start_ms = None;
    let mut frames = 0;
    let mut seconds = instant.unwrap_or(0.);
    let mut dirty = true;
    // Frames in which something moved.
    let mut beast_light = Mat4::IDENTITY;
    let mut shown = 0_usize;
    let mut exposure = 1.;
    let frame = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let next = frame.clone();
    *frame.borrow_mut() = Some(Closure::new(move |ms: f64| unsafe {
        let win = web_sys::window().unwrap();
        if menu.get() {
            prev = ms;
            start_ms = None;
            frames = 0;
            win.request_animation_frame(next.borrow().as_ref().unwrap().as_ref().unchecked_ref())
                .unwrap();
            return;
        }
        let dt = ((ms - prev) as f32 * 0.001).clamp(0., 0.05);
        prev = ms;
        let mut cam = input.borrow_mut();
        if stage.jungle != cam.jungle {
            stage.jungle = cam.jungle;
            if cam.jungle.is_some() {
                roster.remove_attribute("hidden").unwrap();
                for (i, b) in buttons.iter().enumerate() {
                    b.set_attribute(
                        "aria-pressed",
                        if Some(i) == cam.jungle {
                            "true"
                        } else {
                            "false"
                        },
                    )
                    .unwrap();
                }
            } else {
                roster.set_attribute("hidden", "").unwrap();
            }
            dirty = true;
            shown = 0;
            if let Some(id) = cam.jungle {
                let centre = Vec3::new(0., 1.065 + [0.65, 1., 1.4, 2.75, 2.1][id], 0.);
                let r = [2.5, 2.7, 3.2, 5.65, 6.][id];
                let m = Mat4::orthographic_rh_gl(-r, r, -r, r, 0.1, 18.1)
                    * Mat4::look_at_rh(centre + dir * 9., centre, Vec3::Y);
                beast_light = m;
                for p in [lit, hair] {
                    g.use_program(Some(p));
                    matrix(&g, p, "movingLight[0]", m);
                    g.uniform_1_i32(g.get_uniform_location(p, "bestiary").as_ref(), 1);
                }
                heading.set_text_content(Some(
                    [
                        "Wolf",
                        "Bandit",
                        "Clay Guardian",
                        "The Sleeper",
                        "River Serpent",
                    ][id],
                ));
            } else {
                for p in [lit, hair] {
                    g.use_program(Some(p));
                    matrix(&g, p, "movingLight[0]", moving_light[0]);
                    g.uniform_1_i32(g.get_uniform_location(p, "bestiary").as_ref(), 0);
                }
                heading.set_text_content(Some("Jade Ford"));
            }
        }
        if !cam.paused {
            seconds = (seconds + dt) % stage.motion[0].duration();
            dirty = true;
        }
        // Frame the same pose that will be drawn, including on the first
        // paused frame. A one-frame delay shows up in tight portraits.
        if dirty {
            let active = cam.jungle.map_or(0..HEROES, |i| HEROES + i..HEROES + i + 1);
            for id in active {
                stage.poses[id] = if id >= HEROES {
                    stage.motion[id].jungle_pose(seconds)
                } else {
                    stage.motion[id].sample(seconds)
                };
            }
        }
        // Follow the champion until the visitor walks or looks away.
        if cam.moving() {
            wanted.set(None);
        }
        if let (Some(id), Some(view)) = (cam.jungle, wanted.get()) {
            cam.study(
                id,
                matches!(view, View::Face).then(|| stage.beast_face(id)),
                seconds,
            );
        } else if let Some(view) = wanted.get() {
            let hero = cam.hero;
            let (target, gap, fov) = match view {
                View::Face => (stage.face(hero), 0.98, 0.48),
                View::Full => {
                    let cast = crate::spells::smooth(1.15, 2.30, seconds)
                        * (1. - crate::spells::smooth(3.90, 5.30, seconds));
                    let mut at = crate::camera::middle(hero);
                    // Follow the low stance and leave room for spells at the feet.
                    at.y -= cast * [0.03, 0.15, 0.03, 0.22, 0.09, 0.18][hero];
                    let (rest, retreat) = match hero {
                        3 => (2.24, 0.72),
                        5 => (2.15, 0.47),
                        _ => (2.15, 0.22),
                    };
                    (at, rest + cast * retreat, 1.08)
                }
            };
            cam.frame(hero, target, gap, fov);
        }
        let (eye, look) = cam.step(if wanted.get().is_some() && stage.jungle.is_some() {
            0.
        } else {
            dt
        });
        let scale = win
            .device_pixel_ratio()
            .min(1920. / canvas.client_width().max(1) as f64);
        let w = (canvas.client_width() as f64 * scale).max(1.) as i32;
        let h = (canvas.client_height() as f64 * scale).max(1.) as i32;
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
        if dirty {
            g.enable(glow::DEPTH_TEST);
            g.use_program(Some(shadow));
            g.uniform_1_f32(g.get_uniform_location(shadow, "beat").as_ref(), seconds);
            for (id, m) in moving_light.iter().enumerate() {
                if stage.jungle.is_some() {
                    if id == 0 || shown == 0 {
                        moving.tile(&g, id as i32, SHADOW);
                    }
                    if id == 0 {
                        matrix(&g, shadow, "vp", beast_light);
                        stage.render(&g, shadow, Pass::Moving(0));
                    }
                    continue;
                }
                // Far off, a shadow a few frames old looks the same. Two of those are drawn in each frame at most.
                let far = eye.distance(stage.crown(id)) > 4.5;
                if far && !cam.paused && shown > 4 && !(shown + id).is_multiple_of(3) {
                    continue;
                }
                moving.tile(&g, id as i32, SHADOW);
                matrix(&g, shadow, "vp", *m);
                stage.render(&g, shadow, Pass::Moving(id));
            }
            g.disable(glow::DEPTH_TEST);
            shown += 1;
            dirty = false;
        }
        let vp = Mat4::perspective_rh_gl(cam.fov, w as f32 / h as f32, 0.032, 240.)
            * Mat4::look_to_rh(eye, look, Vec3::Y);
        // At the rail the visitor can see whole boats in the water. Reflect
        // only the static scenery, reusing it until the viewpoint changes.
        let bank = crate::spells::smooth(1.35, 2.75, eye.z.abs())
            * crate::spells::smooth(-0.25, 0.45, eye.z.signum() * look.z);
        if bank > 0. && reflected != Some(vp) {
            let flip = Mat4::from_translation(-Vec3::Y) * Mat4::from_scale(Vec3::new(1., -1., 1.));
            let view = vp * flip;
            reflection.begin(&g);
            g.enable(glow::DEPTH_TEST);
            g.use_program(Some(mirror));
            matrix(&g, mirror, "vp", view);
            stage.render(&g, mirror, Pass::Reflection(view));
            g.disable(glow::DEPTH_TEST);
            reflected = Some(vp);
        }
        target.begin(&g);
        let lights = stage.spells(&mut spells, seconds, eye, wanted.get().map(|_| cam.hero));
        let places = std::array::from_fn::<_, HEROES, _>(|i| lights[i].0.to_array());
        let glows = std::array::from_fn::<_, HEROES, _>(|i| lights[i].1.to_array());
        for p in [lit, sky, hair] {
            g.use_program(Some(p));
            g.uniform_3_f32_slice(g.get_uniform_location(p, "eye").as_ref(), &eye.to_array());
            g.uniform_1_f32(
                g.get_uniform_location(p, "time").as_ref(),
                ms as f32 * 0.001,
            );
            if p == sky {
                g.uniform_1_f32(g.get_uniform_location(p, "bankView").as_ref(), bank);
                matrix(&g, p, "inverseVP", vp.inverse());
                // Sky and river are expensive. Shade only samples left clear by the solids.
                g.enable(glow::DEPTH_TEST);
                g.depth_func(glow::LEQUAL);
                g.draw_arrays(glow::TRIANGLES, 0, 3);
                g.depth_func(glow::LESS);
            } else {
                matrix(&g, p, "vp", vp);
                g.uniform_1_f32(g.get_uniform_location(p, "beat").as_ref(), seconds);
                g.uniform_1_f32(
                    g.get_uniform_location(p, "gi").as_ref(),
                    if cam.gi { 1. } else { 0. },
                );
                g.uniform_3_f32_slice(
                    g.get_uniform_location(p, "spellAt").as_ref(),
                    places.as_flattened(),
                );
                g.uniform_3_f32_slice(
                    g.get_uniform_location(p, "spellGlow").as_ref(),
                    glows.as_flattened(),
                );
                g.enable(glow::DEPTH_TEST);
                let pixel = 2. * (cam.fov * 0.5).tan() / h as f32;
                g.uniform_3_f32_slice(
                    g.get_uniform_location(p, "lamp").as_ref(),
                    &stage.lamp().to_array(),
                );
                g.uniform_2_f32(g.get_uniform_location(p, "pixel").as_ref(), pixel, pixel);
                stage.render(
                    &g,
                    p,
                    if p == hair {
                        Pass::Hair(eye, vp)
                    } else {
                        Pass::Lit(vp)
                    },
                );
                g.disable(glow::DEPTH_TEST);
            }
        }
        g.enable(glow::DEPTH_TEST);
        g.use_program(Some(magic));
        matrix(&g, magic, "vp", vp);
        g.uniform_3_f32_slice(
            g.get_uniform_location(magic, "eye").as_ref(),
            &eye.to_array(),
        );
        g.uniform_1_f32(g.get_uniform_location(magic, "beat").as_ref(), seconds);
        air.draw(&g, &spells.corners);
        g.disable(glow::DEPTH_TEST);
        target.resolve(&g);
        g.bind_framebuffer(glow::FRAMEBUFFER, None);
        g.use_program(Some(finish));
        bind(&g, 6, target.color.unwrap());
        bind(&g, 7, target.depth);
        exposure +=
            (1.05 - 0.46 * look.y.max(0.) - 0.34 * dir.dot(look).max(0.).powi(6) - exposure)
                * (1. - (-dt * 2.).exp());
        g.uniform_1_f32(
            g.get_uniform_location(finish, "exposure").as_ref(),
            exposure,
        );
        g.draw_arrays(glow::TRIANGLES, 0, 3);
        win.request_animation_frame(next.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .unwrap();
    }));
    win.request_animation_frame(frame.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .unwrap();
}
