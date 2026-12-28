use crate::config::SourceKind;
use crate::ui::*;
use eframe::egui::{
    self, vec2, Align2, Color32 as Color, FontId, Painter, Pos2, Rect, Sense, Stroke, Ui,
};

#[derive(Clone, Copy)]
pub enum Icon {
    Cloud,
    Moon,
    Flag,
    Quote,
    Day,
    Calendar,
    List,
    Bar,
    Timer,
    Type,
    Eye,
    Hidden,
    Back,
    Forward,
    Save,
    Download,
    Upload,
    Desktop,
    Maximize,
    Grid,
    Plus,
    Layers,
    Clock,
    Network,
    Close,
    Copy,
    Bin,
}

pub fn kind_icon(kind: SourceKind) -> (Icon, Color) {
    match kind {
        SourceKind::Custom => (Icon::Layers, LILAC),
        SourceKind::Weather => (Icon::Cloud, Color::from_rgb(122, 208, 255)),
        SourceKind::Lunar => (Icon::Moon, Color::from_rgb(255, 204, 126)),
        SourceKind::Holiday => (Icon::Flag, Color::from_rgb(253, 153, 138)),
        SourceKind::DailyQuote => (Icon::Quote, Color::from_rgb(135, 218, 194)),
        SourceKind::Date => (Icon::Day, Color::from_rgb(255, 194, 116)),
        SourceKind::Calendar => (Icon::Calendar, LILAC),
        SourceKind::Checklist => (Icon::List, MINT),
        SourceKind::Progress => (Icon::Bar, Color::from_rgb(113, 188, 254)),
        SourceKind::Countdown => (Icon::Timer, Color::from_rgb(255, 144, 159)),
        SourceKind::Empty | SourceKind::FixedText => (Icon::Type, Color::from_rgb(222, 158, 255)),
        _ => (Icon::Network, DIM),
    }
}

pub fn paint(p: &Painter, center: Pos2, icon: Icon, size: f32, color: Color) {
    let scale = size / 24.;
    let pos = |x: f32, y: f32| center + vec2(x - 12., y - 12.) * scale;
    let stroke = Stroke::new((1.8 * scale).max(1.25), color);
    let line = |points: &[(f32, f32)]| {
        p.add(egui::Shape::line(
            points.iter().map(|&(x, y)| pos(x, y)).collect(),
            stroke,
        ));
    };
    let rect = |x, y, w, h, r: f32| {
        p.rect_stroke(
            Rect::from_min_size(pos(x, y), vec2(w, h) * scale),
            r * scale,
            stroke,
        );
    };
    let circle = |r: f32| {
        p.circle_stroke(center, r * scale, stroke);
    };
    use Icon::*;
    match icon {
        Cloud => {
            line(&[
                (6., 19.),
                (3., 18.),
                (2., 15.),
                (3., 12.),
                (5., 11.),
                (6., 7.),
                (9., 5.),
                (12., 5.),
                (15., 7.),
                (16., 10.),
                (19., 10.),
                (22., 13.),
                (22., 16.),
                (20., 19.),
                (6., 19.),
            ]);
        }
        Moon => {
            line(&[
                (11., 3.),
                (7., 4.),
                (4., 7.),
                (3., 11.),
                (4., 15.),
                (7., 19.),
                (11., 21.),
                (15., 21.),
                (19., 19.),
                (21., 15.),
                (17., 16.),
                (13., 15.),
                (10., 12.),
                (9., 8.),
                (11., 3.),
            ]);
            line(&[(18., 3.), (18., 10.)]);
            line(&[(14.5, 6.5), (21.5, 6.5)]);
        }
        Flag => {
            line(&[
                (5., 22.),
                (5., 3.),
                (11., 3.),
                (14., 5.),
                (21., 5.),
                (19., 9.),
                (21., 13.),
                (14., 13.),
                (11., 11.),
                (5., 11.),
            ]);
        }
        Quote => {
            for x in [3., 14.] {
                rect(x, 6., 7., 7., 1.5);
                line(&[(x + 7., 12.), (x + 6., 16.), (x + 2., 19.)]);
            }
        }
        Day => {
            circle(5.);
            for i in 0..8 {
                let d = egui::Vec2::angled(i as f32 * std::f32::consts::FRAC_PI_4);
                p.line_segment([center + d * 8. * scale, center + d * 11. * scale], stroke);
            }
        }
        Calendar => {
            rect(3., 5., 18., 16., 3.);
            line(&[(3., 10.), (21., 10.)]);
            for x in [8., 16.] {
                line(&[(x, 2.), (x, 7.)]);
            }
            for x in [8., 12., 16.] {
                p.circle_filled(pos(x, 15.), scale * 1.2, color);
            }
        }
        List => {
            for y in [6., 12., 18.] {
                line(&[(10., y), (21., y)]);
                line(&[(2., y), (4., y + 2.), (7., y - 2.)]);
            }
        }
        Bar => {
            rect(2., 7., 20., 10., 4.);
            p.rect_filled(
                Rect::from_min_max(pos(5., 10.), pos(14., 14.)),
                scale * 2.,
                color,
            );
        }
        Timer => {
            line(&[(5., 3.), (19., 3.), (19., 7.), (8., 17.), (8., 21.)]);
            line(&[(19., 21.), (5., 21.), (5., 17.), (16., 7.), (16., 3.)]);
        }
        Type => {
            line(&[(4., 8.), (4., 4.), (20., 4.), (20., 8.)]);
            line(&[(12., 4.), (12., 20.)]);
            line(&[(8., 20.), (16., 20.)]);
        }
        Eye | Hidden => {
            line(&[
                (1., 12.),
                (5., 7.),
                (9., 5.),
                (15., 5.),
                (19., 7.),
                (23., 12.),
                (19., 17.),
                (15., 19.),
                (9., 19.),
                (5., 17.),
                (1., 12.),
            ]);
            circle(3.);
            if matches!(icon, Hidden) {
                line(&[(2., 2.), (22., 22.)]);
            }
        }
        Back | Forward => {
            let flip = |x| if matches!(icon, Forward) { 24. - x } else { x };
            line(&[(flip(8.), 3.), (flip(2.), 9.), (flip(8.), 15.)]);
            line(&[
                (flip(2.), 9.),
                (flip(14.), 9.),
                (flip(18.), 10.),
                (flip(21.), 14.),
                (flip(21.), 20.),
            ]);
        }
        Save => {
            line(&[
                (3., 3.),
                (16., 3.),
                (21., 8.),
                (21., 21.),
                (3., 21.),
                (3., 3.),
            ]);
            rect(7., 13., 10., 8., 1.);
            line(&[(8., 3.), (8., 8.), (15., 8.), (15., 3.)]);
        }
        Upload => {
            line(&[(12., 16.), (12., 2.)]);
            line(&[(7., 7.), (12., 2.), (17., 7.)]);
            line(&[(3., 15.), (3., 21.), (21., 21.), (21., 15.)]);
        }
        Download => {
            line(&[(12., 2.), (12., 15.)]);
            line(&[(7., 10.), (12., 15.), (17., 10.)]);
            line(&[(3., 15.), (3., 21.), (21., 21.), (21., 15.)]);
        }
        Desktop => {
            rect(2., 3., 20., 14., 2.);
            line(&[(12., 17.), (12., 21.)]);
            line(&[(7., 21.), (17., 21.)]);
        }
        Maximize => {
            for dx in [-1., 1.] {
                for dy in [-1., 1.] {
                    line(&[
                        (12. + dx * 4., 12. + dy * 9.),
                        (12. + dx * 9., 12. + dy * 9.),
                        (12. + dx * 9., 12. + dy * 4.),
                    ]);
                }
            }
        }
        Grid => {
            for x in [3., 14.] {
                for y in [3., 14.] {
                    rect(x, y, 7., 7., 1.);
                }
            }
        }
        Plus => {
            line(&[(12., 4.), (12., 20.)]);
            line(&[(4., 12.), (20., 12.)]);
        }
        Layers => {
            line(&[(2., 8.), (12., 3.), (22., 8.), (12., 13.), (2., 8.)]);
            for y in [12., 16.] {
                line(&[(2., y), (12., y + 5.), (22., y)]);
            }
        }
        Clock => {
            circle(9.);
            line(&[(12., 6.), (12., 12.), (16., 14.)]);
        }
        Network => {
            circle(10.);
            rect(8., 2., 8., 20., 4.);
            line(&[(2., 12.), (22., 12.)]);
        }
        Close => {
            line(&[(5., 5.), (19., 19.)]);
            line(&[(5., 19.), (19., 5.)]);
        }
        Copy => {
            rect(8., 8., 13., 13., 2.);
            line(&[(16., 5.), (16., 3.), (3., 3.), (3., 16.), (5., 16.)]);
        }
        Bin => {
            line(&[(3., 6.), (21., 6.)]);
            rect(6., 6., 12., 15., 2.);
            line(&[(9., 3.), (15., 3.)]);
        }
    }
}

#[derive(Clone, Copy)]
pub enum Tone {
    Plain,
    Subtle,
    Selected,
    Action,
    Danger,
    Disabled,
}

pub fn button(ui: &mut Ui, icon: Icon, label: &str, tone: Tone) -> egui::Response {
    let text = ui
        .painter()
        .layout_no_wrap(label.into(), FontId::proportional(14.), TEXT);
    let width = if label.is_empty() {
        32.
    } else {
        text.size().x + 48.
    };
    let (r, response) = ui.allocate_exact_size(
        vec2(width, 32.),
        if matches!(tone, Tone::Disabled) {
            Sense::hover()
        } else {
            Sense::click()
        },
    );
    let (fill, fg) = match tone {
        Tone::Action => (
            if response.hovered() {
                Color::from_rgb(128, 109, 246)
            } else {
                PRIMARY
            },
            Color::WHITE,
        ),
        Tone::Disabled => (Color::TRANSPARENT, LINE),
        Tone::Selected => (ACTIVE, LILAC),
        Tone::Danger => (TILE, RED),
        Tone::Subtle => (Color::TRANSPARENT, DIM),
        Tone::Plain => (TILE, TEXT),
    };
    let p = ui.painter();
    p.rect_filled(
        r,
        7.,
        if response.hovered() && !matches!(tone, Tone::Disabled | Tone::Action) {
            HOVER
        } else {
            fill
        },
    );
    if label.is_empty() {
        paint(p, r.center(), icon, 17., fg);
    } else {
        paint(p, r.left_center() + vec2(19., 0.), icon, 17., fg);
        p.text(
            r.left_center() + vec2(36., 0.),
            Align2::LEFT_CENTER,
            label,
            FontId::proportional(14.),
            fg,
        );
    }
    if !matches!(tone, Tone::Disabled) {
        response.on_hover_cursor(egui::CursorIcon::PointingHand)
    } else {
        response
    }
}
