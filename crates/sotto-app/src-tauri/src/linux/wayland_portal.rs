use std::sync::mpsc::{Receiver, Sender};
use std::thread::{self, JoinHandle};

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
        let (stop_tx, stop_rx) = std::sync::mpsc::channel();
        let thread = thread::Builder::new()
            .name("sotto-portal-hotkeys".into())
            .spawn(move || {
                if let Err(err) = run(ptt_trigger, toggle_trigger, events, stop_rx) {
                    log::warn!("portal hotkeys ended: {err}");
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(PortalHotkeys {
            stop: stop_tx,
            thread: Some(thread),
        })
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

fn run(
    ptt_trigger: String,
    toggle_trigger: String,
    events: Sender<HotkeyEvent>,
    stop: Receiver<()>,
) -> Result<(), String> {
    async_std::task::block_on(async {
        let app_id: AppID = APP_ID
            .try_into()
            .map_err(|e| format!("app id: {e:?}"))?;
        register_host_app(app_id.clone())
            .await
            .map_err(|e| e.to_string())?;

        let portal = GlobalShortcuts::new().await.map_err(|e| e.to_string())?;
        let session = portal.create_session().await.map_err(|e| e.to_string())?;
        let mut activated = portal.receive_activated().await.map_err(|e| e.to_string())?;
        let mut deactivated = portal.receive_deactivated().await.map_err(|e| e.to_string())?;

        let shortcuts = [
            NewShortcut::new(PTT_ID, "Sotto push-to-talk").preferred_trigger(ptt_trigger.as_str()),
            NewShortcut::new(TOGGLE_ID, "Sotto toggle dictation")
                .preferred_trigger(toggle_trigger.as_str()),
        ];
        let request = portal
            .bind_shortcuts(&session, &shortcuts, None::<&WindowIdentifier>, Default::default())
            .await
            .map_err(|e| e.to_string())?;
        let _response = request.response().map_err(|e| e.to_string())?;

        while stop.try_recv().is_err() {
            let wait = async_std::future::timeout(
                std::time::Duration::from_millis(250),
                async {
                    futures_util::select! {
                        a = activated.next() => a.map(|r| (true, r)),
                        d = deactivated.next() => d.map(|r| (false, r)),
                    }
                },
            )
            .await;

            let Ok(Ok((is_activate, item))) = wait else {
                continue;
            };
            let Ok(info) = item else { continue };
            let id = info.shortcut_id();
            let ev = match (is_activate, id) {
                (true, PTT_ID) => HotkeyEvent::PushToTalkPress,
                (false, PTT_ID) => HotkeyEvent::PushToTalkRelease,
                (true, TOGGLE_ID) => HotkeyEvent::TogglePress,
                (false, TOGGLE_ID) => HotkeyEvent::ToggleRelease,
                _ => continue,
            };
            let _ = events.send(ev);
        }
        Ok(())
    })
}