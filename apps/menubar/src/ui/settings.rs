use rune::{Cursor, El, Tx, col, el, row, spacer};
use rune_notify::Permission;
use serde_json::json;

use super::icons;
use super::kit::{self, BODY, Look, NUMBERS, SMALL, button, field, glyph, icon_button, say, setting, toggle};
use super::moves;
use crate::format::{money, percent};
use crate::model::{Budget, Overview, Provider};
use crate::state::{Call, Menu, State};

pub fn make_default(provider: &str) -> Call {
    Call::post(format!("/providers/{provider}/default"), json!({}))
}

pub fn view(state: &State, overview: &Overview) -> El {
    col()
        .gap(20.0)
        .children(
            (!overview.providers.is_empty() || overview.settings.provider_idle_minutes.is_none())
                .then(|| kit::section("VMs", None, vms(state, overview))),
        )
        .child(kit::section("Budget", None, budget(state, &overview.budget)).key("budget-section"))
        .child(kit::section("This app", None, app(state)))
        .child(kit::section("VM Bridge", None, bridge(state, overview)).key("vm-bridge"))
}

fn vms(state: &State, overview: &Overview) -> El {
    let mut lines = Vec::new();
    if overview.settings.provider_idle_minutes.is_none() {
        lines.push(setting("Sleep after idle", None, idle_control(state, None, overview.settings.idle_minutes)));
    }
    if let Some(provider) =
        overview.providers.iter().find(|provider| provider.is_default || overview.default_provider.as_ref() == Some(&provider.id))
    {
        let picker = row()
            .key("default-provider")
            .role("button")
            .label("New VMs go to")
            .h(30.0)
            .px(8.0)
            .gap(6.0)
            .items_center()
            .radius(15.0)
            .fill(kit::inset())
            .focusable(true)
            .focus_ring(2.0, 0.0, kit::primary().alpha(0.5))
            .cursor(Cursor::Pointer)
            .hover_fill(kit::accent())
            .on_press(|state: &mut State| state.menu = Some(Menu::DefaultProvider))
            .child(kit::logo(state, &provider.id, 16.0))
            .child(say(&*provider.label, BODY, kit::foreground()))
            .child(glyph(&icons::DOWN, 13.0, kit::muted_text()));
        lines.push(setting("New VMs go to", None, picker));
    }
    let mut section = col().gap(16.0);
    if !lines.is_empty() {
        section = section.child(kit::rows(lines));
    }
    if overview.settings.provider_idle_minutes.is_some() && !overview.providers.is_empty() {
        let controls = overview.providers.iter().map(|provider| {
            let idle = overview.settings.idle_for(provider);
            setting(&provider.label, None, idle_control(state, Some(provider), idle))
        });
        section = section.child(kit::section("Sleep after idle", None, kit::rows(controls)));
    }
    section
}

fn idle_control(state: &State, provider: Option<&Provider>, idle: u32) -> El {
    let step = |key: &str, image, label: &str, to: u32| {
        let id = provider.map(|p| p.id.clone());
        let label = provider.map_or_else(|| label.to_owned(), |p| format!("{} · {label}", p.label));
        let key = provider.map_or_else(|| key.to_owned(), |p| format!("{key}-{}", p.id));
        let button = icon_button(key, image, &label, state.on_server(move |state| state.set_idle(id.as_deref(), idle, to)));
        if state.busy() || idle == to { button.disabled(true).opacity(0.45) } else { button }
    };
    let less = (idle.saturating_sub(1) / 5 * 5).max(1);
    let more = (idle.min(240) / 5 * 5 + 5).min(240);
    row()
        .key(provider.map_or("idle-global", |p| &p.id).to_owned())
        .items_center()
        .child(step("idle-less", &icons::MINUS, "Sleep sooner", less))
        .child(row().w(52.0).center().child(moves::reading("idle", &format!("{idle} min"), NUMBERS, kit::foreground())))
        .child(step("idle-more", &icons::ADD, "Sleep later", more))
}

fn budget(state: &State, budget: &Budget) -> El {
    let spent = money(budget.spent.amount, budget.spent.partial);
    let share = budget.monthly_usd.map(|monthly| budget.spent.amount / monthly);
    let color = kit::budget_color(budget.level);
    let amount = match budget.monthly_usd {
        Some(monthly) => format!("{spent} of {}", money(monthly, false)),
        None => spent,
    };
    let label = row()
        .child(say("Spent this month (estimate)", SMALL, kit::muted_text()))
        .child(spacer())
        .children(share.map(|share| say(percent(share), NUMBERS, kit::muted_text())));
    let head =
        col().gap(4.0).child(label).child(moves::reading("budget-spent", &amount, kit::TITLE.features("'tnum' 1"), kit::foreground()));
    let bar = share.map(|share| {
        el().h(4.0)
            .w_full()
            .radius(2.0)
            .fill(kit::accent())
            .child(moves::fill(el().h(4.0).w_frac((share as f32).clamp(0.0, 1.0)).radius(2.0).fill(color)))
    });
    let hint = if budget.monthly_usd.is_some() { "New monthly budget, empty for none" } else { "Monthly budget in dollars" };
    let form = row()
        .gap(8.0)
        .items_center()
        .child(
            field(
                "budget",
                "Monthly budget",
                &state.fields.budget,
                hint,
                false,
                |state| &mut state.fields.budget,
                state.on_server(State::save_budget),
            )
            .grow(1.0)
            .min_w(0.0),
        )
        .child(button("budget-save", "Save", None, Look::Secondary, !state.busy(), state.on_server(State::save_budget)).h(34.0));
    let top = col().padding(12.0).gap(10.0).child(head).children(bar).child(form);
    let stop = budget.stop_at_limit;
    let mut lines = vec![top];
    if budget.monthly_usd.is_some() {
        lines.push(toggle(state, "budget-stop", "Pause new VMs and wakes at the budget", None, stop, move |state| {
            state.call(Call::put("/budget", json!({ "stopAtLimit": !stop })))
        }));
    }
    kit::rows(lines)
}

fn app(state: &State) -> El {
    let on = state.saved.notifications();
    let blocked = (on && state.permission == Permission::Denied).then(|| "Blocked in System Settings".into());
    kit::rows([
        toggle(state, "notifications", "Notifications", blocked, on, move |state| state.set_notifications(!on)),
        toggle(state, "login-item", "Open at login", None, state.opens_at_login, |state| state.set_opens_at_login(!state.opens_at_login)),
    ])
}

fn bridge(state: &State, overview: &Overview) -> El {
    let server = state.server();
    let version = say(format!("v{}", overview.bridge.version), kit::MONO, kit::muted_text());
    let mut lines = vec![setting(server.name(), Some(server.origin.clone()), version)];
    if let Some(update) = &overview.bridge.update {
        let title = if update.installing {
            format!("Updating to {}...", update.version)
        } else {
            format!("VM Bridge {} is available", update.version)
        };
        let control = match update.how.as_str() {
            _ if update.installing => el(),
            "dashboard" => {
                let label = if update.error.is_some() { "Try again" } else { "Update" };
                button(
                    "update",
                    label,
                    None,
                    Look::Primary,
                    !state.busy(),
                    state.on_server(|state| state.call(Call::post("/update", json!({})))),
                )
            }
            "command" => icon_button("update-copy", &icons::COPY, "Copy command", |state: &mut State, tx: &mut Tx| {
                tx.copy("vmbridge update");
                state.say("Command copied", false);
            }),
            _ => button("update-how", "How to update", None, Look::Secondary, true, super::open_dashboard),
        };
        let command = || say("vmbridge update", kit::MONO, kit::muted_text());
        let detail = match &update.error {
            Some(error) if !update.installing => Some(say(&**error, SMALL, kit::destructive()).max_lines(2)),
            _ => (update.how == "command").then(command),
        };
        lines.push(kit::entry(title, detail, control));
    } else {
        let check = button("update-check", "Check", None, Look::Secondary, !state.busy(), state.on_server(State::check_for_updates));
        lines.push(setting("Check for updates", None, check));
    }
    if let Some(on) = overview.settings.auto_update {
        let waits = overview.bridge.temporary_address.then(|| "Waits, as a restart changes your address".to_owned());
        lines.push(toggle(state, "auto-update", "Update automatically", waits, on, move |state| {
            state.call(Call::put("/settings", json!({ "autoUpdate": !on })))
        }));
    }
    let buttons = row()
        .padding(12.0)
        .gap(8.0)
        .child(button("sign-out", "Sign out", Some(&icons::LOGOUT), Look::Secondary, true, state.on_server(State::sign_out)).grow(1.0))
        .child(button("quit", "Quit", Some(&icons::POWER), Look::Secondary, true, |_: &mut State, tx: &mut Tx| tx.quit()).grow(1.0));
    lines.push(buttons);
    kit::rows(lines)
}
