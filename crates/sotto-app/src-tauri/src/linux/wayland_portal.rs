use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ashpd::desktop::global_shortcuts::{GlobalShortcuts, NewShortcut};
use ashpd::{register_host_app, AppID, WindowIdentifier};
use futures_util::StreamExt;
use sotto_core::hotkey::HotkeyEvent;
use sotto_core::shortcut::Shortcut;

use crate::hotkeys::shortcut_to_portal_trigger;

const PTT_ID: &str = "sotto-push-to-talk";
const TOGGLE_ID: &str = "sotto-toggle";
const APP_ID: &str = "app.sotto.dictation";

pub struct PortalHotkeys {
    stop: Sender<()>,
    thread: Option<JoinHandle<()>>,
}

impl PortalHotkeys {
    pub fn start(
        ptt: &Shortcut,
        toggle: &Shortcut,
        events: Sender<HotkeyEvent>,
    ) -> Result<PortalHotkeys, String> {
        let ptt_trigger = shortcut_to_portal_trigger(ptt)
            .ok_or_else(|| "push-to-talk shortcut cannot be used with the portal".to_owned())?;
        let toggle_trigger = shortcut_to_portal_trigger(toggle)
            .ok_or_else(|| "toggle shortcut cannot be used with the portal".to_owned())?;
        let (stop_tx, stop_rx) = mpsc::channel();
        let (ready_tx, ready_rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("sotto-portal-hotkeys".into())
            .spawn(move || {
                if let Err(err) = run(ptt_trigger, toggle_trigger, events, stop_rx, ready_tx) {
                    log::warn!("portal hotkeys ended: {err}");
                }
            })
            .map_err(|e| e.to_string())?;
        match ready_rx.recv_timeout(Duration::from_secs(60)) {
            Ok(Ok(())) => Ok(PortalHotkeys {
                stop: stop_tx,
                thread: Some(thread),
            }),
            Ok(Err(err)) => {
                let _ = stop_tx.send(());
                let _ = thread.join();
                Err(err)
            }
            Err(_) => {
                let _ = stop_tx.send(());
                Err("portal shortcut bind timed out".to_owned())
            }
        }
    }
}

impl Drop for PortalHotkeys {
    fn drop(&mut self) {
        let _ = self.stop.send(());
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn map_id(id: &str, pressed: bool) -> Option<HotkeyEvent> {
    match (pressed, id) {
        (true, PTT_ID) => Some(HotkeyEvent::PushToTalkPress),
        (false, PTT_ID) => Some(HotkeyEvent::PushToTalkRelease),
        (true, TOGGLE_ID) => Some(HotkeyEvent::TogglePress),
        (false, TOGGLE_ID) => Some(HotkeyEvent::ToggleRelease),
        _ => None,
    }
}

fn run(
    ptt_trigger: String,
    toggle_trigger: String,
    events: Sender<HotkeyEvent>,
    stop: Receiver<()>,
    ready: Sender<Result<(), String>>,
) -> Result<(), String> {
    async_std::task::block_on(async {
        let bind = async {
            if let Ok(app_id) = APP_ID.parse::<AppID>() {
                let _ = register_host_app(app_id).await;
            }
            let portal = GlobalShortcuts::new().await.map_err(|e| e.to_string())?;
            let session = portal.create_session().await.map_err(|e| e.to_string())?;
            let activated = portal
                .receive_activated()
                .await
                .map_err(|e| e.to_string())?
                .fuse();
            let deactivated = portal
                .receive_deactivated()
                .await
                .map_err(|e| e.to_string())?
                .fuse();
            let shortcuts = [
                NewShortcut::new(PTT_ID, "Sotto push-to-talk")
                    .preferred_trigger(ptt_trigger.as_str()),
                NewShortcut::new(TOGGLE_ID, "Sotto toggle dictation")
                    .preferred_trigger(toggle_trigger.as_str()),
            ];
            let request = portal
                .bind_shortcuts(&session, &shortcuts, None::<&WindowIdentifier>)
                .await
                .map_err(|e| e.to_string())?;
            let _response = request.response().map_err(|e| e.to_string())?;
            Ok::<_, String>((portal, session, activated, deactivated))
        }
        .await;

        let (_portal, _session, mut activated, mut deactivated) = match bind {
            Ok(parts) => {
                let _ = ready.send(Ok(()));
                parts
            }
            Err(err) => {
                let _ = ready.send(Err(err.clone()));
                return Err(err);
            }
        };

        while stop.try_recv().is_err() {
            enum Tick {
                Press(String),
                Release(String),
                Idle,
            }
            let tick = async_std::future::timeout(Duration::from_millis(250), async {
                futures_util::select! {
                    a = activated.next() => match a {
                        Some(info) => Tick::Press(info.shortcut_id().to_owned()),
                        None => Tick::Idle,
                    },
                    d = deactivated.next() => match d {
                        Some(info) => Tick::Release(info.shortcut_id().to_owned()),
                        None => Tick::Idle,
                    },
                }
            })
            .await
            .unwrap_or(Tick::Idle);

            let ev = match tick {
                Tick::Press(id) => map_id(&id, true),
                Tick::Release(id) => map_id(&id, false),
                Tick::Idle => None,
            };
            if let Some(ev) = ev {
                let _ = events.send(ev);
            }
        }
        Ok(())
    })
}