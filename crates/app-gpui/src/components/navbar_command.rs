use gpui_kit::{
    Context, ElementId, InteractiveElement, IntoElement, ParentElement, StatefulInteractiveElement,
    Styled, div, px,
};
use umuryango_i18n::{Locale, t};

use crate::RootView;
use crate::common::{
    Command, CommandDialog, CommandEmpty, CommandGroup, CommandInput, CommandItem, CommandList,
    CommandSeparator, Kbd,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::components::navbar::NavbarInputs;
use crate::components::wallet_card::WalletCard;
use crate::state::{ActiveModal, AppState, Screen};
use crate::theme::{SemanticTheme, ThemeMode};

pub(crate) fn render_command_dialog(
    id: impl Into<ElementId>,
    state: &AppState,
    inputs: &NavbarInputs,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    let loc = state.locale;
    let query = state.command_query.trim().to_lowercase();
    let is_family_scope = state.active_scope.is_family();
    let active_family_id = state.active_scope.family_id();
    let is_dark = state.theme_mode == ThemeMode::Dark;

    let matches_query = |label: &str| query.is_empty() || label.to_lowercase().contains(&query);

    let mut workspace_items = Vec::new();
    let personal_label = t(loc, "scopes.personal_workspace");
    if matches_query(&personal_label) {
        workspace_items.push(
            CommandItem::new("cmd-ws-personal", personal_label)
                .icon(AppIcon::PersonalWallet)
                .checked(!is_family_scope)
                .theme(theme)
                .on_select(cx.listener(|this, _, _, cx| {
                    this.switch_to_personal_scope(cx);
                }))
                .into_any_element(),
        );
    }
    for fam in &state.families {
        if matches_query(&fam.name) {
            let fid = fam.id;
            workspace_items.push(
                CommandItem::new(format!("cmd-ws-fam-{fid}"), fam.name.clone())
                    .icon(AppIcon::FamilyLedger)
                    .checked(active_family_id == Some(fid))
                    .theme(theme)
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.switch_to_family_by_id(fid, cx);
                    }))
                    .into_any_element(),
            );
        }
    }
    let setup_family_label = t(loc, "members.setup_family_btn");
    if matches_query(&setup_family_label) {
        workspace_items.push(
            CommandItem::new("cmd-ws-onboarding", setup_family_label)
                .icon(AppIcon::Add)
                .theme(theme)
                .on_select(cx.listener(|this, _, _, cx| {
                    this.open_family_settings(cx);
                }))
                .into_any_element(),
        );
    }

    let nav_entries = [
        (
            "cmd-nav-dashboard",
            Screen::Dashboard,
            AppIcon::Dashboard,
            t(loc, "nav.dashboard"),
        ),
        (
            "cmd-nav-transactions",
            Screen::Transactions,
            AppIcon::Transactions,
            t(loc, "nav.transactions"),
        ),
        (
            "cmd-nav-loans",
            Screen::Loans,
            AppIcon::Loans,
            t(loc, "nav.loans"),
        ),
        (
            "cmd-nav-plans",
            Screen::Plans,
            AppIcon::FuturePlans,
            t(loc, "nav.plans"),
        ),
        (
            "cmd-nav-projects",
            Screen::Projects,
            AppIcon::Projects,
            t(loc, "nav.projects"),
        ),
        (
            "cmd-nav-reports",
            Screen::Reports,
            AppIcon::Reports,
            t(loc, "nav.reports"),
        ),
        (
            "cmd-nav-notifications",
            Screen::Notifications,
            AppIcon::Bell,
            t(loc, "nav.notifications"),
        ),
        (
            "cmd-nav-members",
            Screen::Members,
            AppIcon::Members,
            t(loc, "nav.members"),
        ),
        (
            "cmd-nav-settings",
            Screen::Settings,
            AppIcon::Settings,
            t(loc, "nav.settings"),
        ),
    ];

    let mut nav_items = Vec::new();
    for (item_id, screen, icon, label) in nav_entries {
        if matches_query(&label) {
            nav_items.push(
                CommandItem::new(item_id, label)
                    .icon(icon)
                    .checked(state.current_screen == screen)
                    .theme(theme)
                    .on_select(cx.listener(move |this, _, _, cx| {
                        this.select_screen(screen, cx);
                    }))
                    .into_any_element(),
            );
        }
    }

    let mut wallet_items = Vec::new();
    for wallet in &state.wallets {
        let label = format!("{} ({})", wallet.name, WalletCard::format_balance(wallet));
        if matches_query(&label) {
            let icon = WalletCard::channel_icon(wallet.channel);
            wallet_items.push(
                CommandItem::new(format!("cmd-wallet-{}", wallet.id), label)
                    .icon(icon)
                    .theme(theme)
                    .on_select(cx.listener(|this, _, _, cx| {
                        this.select_screen(Screen::Dashboard, cx);
                    }))
                    .into_any_element(),
            );
        }
    }

    let mut action_items = Vec::new();
    let quick_log_label = t(loc, "dashboard.quick_log_btn");
    if matches_query(&quick_log_label) {
        action_items.push(
            CommandItem::new("cmd-act-quick-entry", quick_log_label)
                .icon(AppIcon::Add)
                .theme(theme)
                .on_select(cx.listener(|this, _, window, cx| {
                    this.state.show_command_palette = false;
                    this.open_quick_entry(window, cx);
                }))
                .into_any_element(),
        );
    }
    if state.can_create_wallet() {
        let add_wallet_label = t(loc, "wallets.add_wallet");
        if matches_query(&add_wallet_label) {
            action_items.push(
                CommandItem::new("cmd-act-add-wallet", add_wallet_label)
                    .icon(AppIcon::PersonalWallet)
                    .theme(theme)
                    .on_select(cx.listener(|this, _, window, cx| {
                        this.state.show_command_palette = false;
                        this.open_modal(ActiveModal::AddWallet, window, cx);
                    }))
                    .into_any_element(),
            );
        }
    }
    let theme_label = t(
        loc,
        if is_dark {
            "common.light_mode"
        } else {
            "common.dark_mode"
        },
    );
    if matches_query(&theme_label) {
        action_items.push(
            CommandItem::new("cmd-act-theme", theme_label)
                .icon(if is_dark { AppIcon::Sun } else { AppIcon::Moon })
                .theme(theme)
                .on_select(cx.listener(|this, _, _, cx| {
                    this.state.show_command_palette = false;
                    this.toggle_theme(cx);
                }))
                .into_any_element(),
        );
    }

    let has_any = !workspace_items.is_empty()
        || !nav_items.is_empty()
        || !wallet_items.is_empty()
        || !action_items.is_empty();

    let mut list = CommandList::new("navbar-command-list");
    if !has_any {
        list = list.child(CommandEmpty::new(t(loc, "nav.command_empty")).theme(theme));
    } else {
        let mut needs_sep = false;
        if !workspace_items.is_empty() {
            list = list.child(
                CommandGroup::new()
                    .heading(t(loc, "nav.workspaces_group"))
                    .theme(theme)
                    .children(workspace_items),
            );
            needs_sep = true;
        }
        if !nav_items.is_empty() {
            if needs_sep {
                list = list.child(CommandSeparator::new().theme(theme));
            }
            list = list.child(
                CommandGroup::new()
                    .heading(t(loc, "nav.command_navigation"))
                    .theme(theme)
                    .children(nav_items),
            );
            needs_sep = true;
        }
        if !wallet_items.is_empty() {
            if needs_sep {
                list = list.child(CommandSeparator::new().theme(theme));
            }
            list = list.child(
                CommandGroup::new()
                    .heading(t(loc, "wallets.title"))
                    .theme(theme)
                    .children(wallet_items),
            );
            needs_sep = true;
        }
        if !action_items.is_empty() {
            if needs_sep {
                list = list.child(CommandSeparator::new().theme(theme));
            }
            list = list.child(
                CommandGroup::new()
                    .heading(t(loc, "nav.command_actions"))
                    .theme(theme)
                    .children(action_items),
            );
        }
    }

    CommandDialog::new(id)
        .open(state.show_command_palette)
        .theme(theme)
        .on_open_change(cx.listener(|this, next, window, cx| {
            this.set_command_palette_open(*next, window, cx);
        }))
        .child(
            Command::new("navbar-command-surface")
                .theme(theme)
                .child(CommandInput::new(&inputs.command_search).theme(theme))
                .child(list),
        )
}

fn search_shortcut_label() -> &'static str {
    if cfg!(target_os = "macos") {
        "⌘K"
    } else {
        "Ctrl K"
    }
}

pub(crate) fn render_search_trigger(
    loc: Locale,
    theme: &SemanticTheme,
    cx: &Context<RootView>,
) -> impl IntoElement {
    div()
        .id("navbar-search-trigger")
        .h(px(34.0))
        .w(px(260.0))
        .px(px(12.0))
        .flex()
        .flex_row()
        .items_center()
        .gap(px(8.0))
        .border_1()
        .border_color(theme.border_subtle)
        .bg(theme.bg_canvas)
        .cursor_pointer()
        .hover(|s| s.bg(theme.bg_surface))
        .on_click(cx.listener(|this, _, window, cx| {
            this.open_command_palette(window, cx);
        }))
        .child(app_icon(
            AppIcon::Search,
            IconSize::Sm,
            IconTone::Muted,
            theme,
        ))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_xs()
                .text_color(theme.text_muted)
                .truncate()
                .child(t(loc, "nav.search_placeholder")),
        )
        .child(
            Kbd::new(search_shortcut_label())
                .theme(theme)
                .h(px(20.0))
                .px(px(6.0)),
        )
}
