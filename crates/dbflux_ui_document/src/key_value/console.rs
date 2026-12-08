//! The native command console under the key list and value pane
//! (`Ctrl+\``), shown when the connection's driver advertises
//! `DriverCapabilities::NATIVE_CONSOLE`. Execution, confirmation, audit and
//! history live in `crate::console`; this file only docks it and keeps the
//! document's focus bookkeeping in step with it.

use super::{KeyValueDocument, KeyValueFocusMode};
use crate::console::{NativeConsole, NativeConsoleEvent, NativeConsoleTarget};
use crate::handle::DocumentEvent;
use dbflux_app::keymap::ContextId;
use dbflux_ui_base::AppStateEntity;
use gpui::*;
use uuid::Uuid;

impl KeyValueDocument {
    /// The console for `profile_id`, or `None` when its driver offers none.
    pub(super) fn build_console(
        profile_id: Uuid,
        database: &str,
        app_state: Entity<AppStateEntity>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Entity<NativeConsole>, Subscription)> {
        let profile = app_state
            .read(cx)
            .connections()
            .get(&profile_id)
            .and_then(|connected| connected.connection.metadata().native_console())?;

        let target = NativeConsoleTarget {
            profile_id,
            database: Some(database.to_string()),
            label: super::parsing::database_label(database),
        };

        let console = cx.new(|cx| {
            NativeConsole::new(target, profile, ContextId::KeyValue, app_state, window, cx)
        });

        let subscription = cx.subscribe(&console, Self::on_console_event);

        Some((console, subscription))
    }

    fn on_console_event(
        &mut self,
        _console: Entity<NativeConsole>,
        event: &NativeConsoleEvent,
        cx: &mut Context<Self>,
    ) {
        match event {
            NativeConsoleEvent::InputFocused => {
                self.focus_mode = KeyValueFocusMode::TextInput;
                cx.emit(DocumentEvent::RequestFocus);
                cx.notify();
            }
            // A command may have changed the open key or the key list; the
            // value is cheap to re-read.
            NativeConsoleEvent::Executed { succeeded, .. } => {
                if *succeeded {
                    self.reload_selected_value(cx);
                }
            }
        }
    }

    /// Shows or hides the console (`Ctrl+\``), moving focus into it when it
    /// opens and back to the key list when it closes. Returns false when the
    /// connection has no console.
    pub(super) fn toggle_console(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(console) = self.console.clone() else {
            return false;
        };

        let open = console.update(cx, |console, cx| console.toggle(window, cx));

        if open {
            self.focus_mode = KeyValueFocusMode::TextInput;
        } else {
            self.focus_mode = KeyValueFocusMode::List;
            self.focus_handle.focus(window, cx);
        }

        cx.notify();
        true
    }

    pub(super) fn console_has_pending(&self, cx: &App) -> bool {
        self.console
            .as_ref()
            .is_some_and(|console| console.read(cx).has_pending())
    }

    pub(super) fn confirm_console_command(&mut self, cx: &mut Context<Self>) {
        if let Some(console) = self.console.clone() {
            console.update(cx, |console, cx| console.confirm_pending(cx));
        }
    }

    pub(super) fn cancel_console_command(&mut self, cx: &mut Context<Self>) {
        if let Some(console) = self.console.clone() {
            console.update(cx, |console, cx| console.cancel_pending(cx));
        }
    }

    /// The docked console, under the key context existing predicates name.
    pub(super) fn render_console(&self) -> Option<Div> {
        let console = self.console.clone()?;

        Some(
            div()
                .key_context(dbflux_components::key_contexts::KEY_VALUE_CONSOLE)
                .flex()
                .flex_col()
                .flex_none()
                .child(console),
        )
    }
}
