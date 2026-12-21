use super::*;
use crate::phone::Control;

impl Reader {
    pub(super) fn phone_button(&self, cx: &Cx<Self>) -> El {
        let label = match &self.phone.session {
            Some(s) if s.stopping => "Stopping…",
            Some(s) if s.pairing.is_none() => "Connecting…",
            Some(_) => "Sharing",
            None => "Pair phone",
        };
        self.btn(
            cx,
            label,
            Cmd::Phone(Control::Open),
            self.phone.session.is_some(),
        )
    }
    pub(super) fn phone_overlay(&self, cx: &Cx<Self>, viewport: (f32, f32)) -> Option<El> {
        if !self.phone.open {
            return None;
        }
        let (_, _, surface, ink, muted, accent, soft) = PALETTES[self.s.theme];
        let button =
            |label: &str, control, active| self.btn(cx, label, Cmd::Phone(control), active);
        let phone = &self.phone;
        let mut body = col()
            .w(620.)
            .padding(24.)
            .gap(14.)
            .radius(28.)
            .fill(rgb(surface))
            .child(
                row()
                    .justify_between()
                    .child(text("Pair phone", 26., ink))
                    .child(button("Close", Control::Close, false)),
            );
        let folder = phone
            .session
            .as_ref()
            .map(|s| &s.folder)
            .or(self.s.library.as_ref());
        if let Some(folder) = folder {
            body = body.child(
                text(folder.to_string_lossy(), 14., muted)
                    .truncate()
                    .w_full(),
            );
        }
        if let Some(session) = &phone.session {
            if session.stopping {
                body = body.child(text("Stopping sharing…", 18., ink));
            } else if let Some(pair) = &session.pairing {
                let shown = phone.reveal_until.is_some();
                let mut instructions=col().min_w(0.).grow(1.).gap(10.)
                    .child(text("Sharing via OpenTunnel",19.,accent))
                    .child(text("On Android, open Pair PC → Scan QR. Check the address before connecting.",16.,ink))
                    .child(text(&pair.address,14.,muted))
                    .child(row().child(button(if shown{"Hide QR"}else{"Show QR"},if shown{Control::Hide}else{Control::Reveal},!shown)));
                if shown {
                    instructions =
                        instructions.child(text("QR hides after 60 seconds.", 14., muted));
                }
                if session.models_enabled {
                    instructions = instructions.child(text("PC models enabled for this link", 14., accent));
                } else {
                    instructions = instructions.child(text("Papers and notes only", 14., muted));
                }
                let mut details = rune::row().items_center().gap(20.);
                if shown {
                    details = details.child(
                        rune::el()
                            .key("phone-qr")
                            .label("Private pairing QR code")
                            .size(224., 224.)
                            .shrink_by(0.)
                            .pixels(&pair.qr),
                    );
                }
                body=body.child(details.child(instructions))
                    .child(text(if phone.copied{"Private link copied. Use Pair PC on your phone."}else{"Anyone with the link can download PDFs and edit synced notes. Close to pause. Reopen to resume."},14.,ink).fill(rgb(soft)).radius(12.).padding(10.))
                    .child(row().justify_between().child(button("Copy pairing link",Control::Copy,false)).child(button("Stop sharing",Control::Stop,false)));
            } else {
                body = body
                    .child(text("Connecting to OpenTunnel…", 18., accent))
                    .child(text(
                        "You can keep reading while the connection starts.",
                        16.,
                        muted,
                    ))
                    .child(row().child(button("Cancel connection", Control::Stop, false)));
            }
        } else if !folder.is_some_and(|dir| dir.is_dir()) {
            body = body.child(text("Choose the PDF folder you want to share with your phone.", 17., ink))
                .child(self.btn(cx, "Choose folder", Cmd::Folder, true));
        } else {
            body=body.child(text("Share this folder via OpenTunnel?",20.,ink))
                .child(text("Opened papers sync automatically. Anyone with the link can download PDFs and edit notes and progress. Close to pause. Reopen to resume.",16.,muted));
            body = body.child(row().child(button(
                if phone.allow_models {
                    "PC models on"
                } else {
                    "Allow PC models"
                },
                Control::ToggleModels,
                phone.allow_models,
            )));
            body=body.child(text(if phone.allow_models{
                "Anyone with the link can use configured models and spend provider credit. Keys stay on this PC. With no models configured, only papers and notes sync."
            }else{"Papers and notes sync. PC models are off."},15.,muted));
            if let Some(error) = &phone.error {
                body = body.child(
                    text(error, 15., ink)
                        .padding(12.)
                        .radius(12.)
                        .fill(rgb(soft)),
                )
            }
            body = body.child(row().child(button("Start sharing", Control::Start, true)));
        }
        Some(
            rune::col()
                .key("phone-dialog")
                .modal(false, |r: &mut Reader| {
                    r.phone.open = false;
                    r.phone.reveal_until = None;
                    r.phone.copied = false;
                })
                .transition(rune::Transition::none())
                .instant_changes()
                .absolute(0., 0.)
                .size(viewport.0, viewport.1)
                .hit()
                .fill(rgb(0x0c1219).alpha(0.58))
                .scroll(rune::ScrollSpec {
                    stick_bottom: false,
                })
                .child(
                    col()
                        .w_full()
                        .min_h_frac(1.)
                        .center()
                        .padding(16.)
                        .child(body),
                ),
        )
    }
}
