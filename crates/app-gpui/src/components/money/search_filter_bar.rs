//! Pill search input with an anchored filter dropdown menu on the left and search icon on the right.

use std::rc::Rc;

use gpui_kit::component::input::InputState;
use gpui_kit::{
    Context, Entity, InteractiveElement, IntoElement, ParentElement, Styled, Window, div, px,
};

use crate::RootView;
use crate::common::{
    DropdownMenu, DropdownMenuContent, DropdownMenuGroup, DropdownMenuItem, DropdownMenuSeparator,
    DropdownMenuTrigger, Input, PopoverAlign, PopoverSide, PresetRadius,
};
use crate::components::icon::{AppIcon, IconSize, IconTone, app_icon};
use crate::theme::SemanticTheme;

pub type SearchFilterAction = Rc<dyn Fn(&mut RootView, &mut Window, &mut Context<RootView>)>;

/// Single option or action rendered inside [`SearchFilterBar`]'s left filter menu.
#[derive(Clone)]
pub struct SearchFilterMenuItem {
    pub id: String,
    pub label: String,
    pub checked: bool,
    pub icon: Option<AppIcon>,
    pub separator_before: bool,
    pub on_select: SearchFilterAction,
}

pub struct SearchFilterBar;

impl SearchFilterBar {
    pub fn render(
        id: &'static str,
        search_input: &Entity<InputState>,
        menu_open: bool,
        menu_items: Vec<SearchFilterMenuItem>,
        theme: &SemanticTheme,
        cx: &Context<RootView>,
    ) -> impl IntoElement {
        let view_for_menu = cx.entity().clone();
        let mut group = DropdownMenuGroup::new();

        for item in menu_items {
            if item.separator_before {
                group = group.child(DropdownMenuSeparator::new().theme(theme));
            }
            let view = view_for_menu.clone();
            let cb = item.on_select.clone();
            let mut menu_item = DropdownMenuItem::new(item.id, item.label)
                .uppercase(false)
                .theme(theme)
                .on_click(move |_ev, window, cx| {
                    view.update(cx, |this, cx| {
                        this.state.money_filter_menu_open = false;
                        cb(this, window, cx);
                    });
                });
            if let Some(icon) = item.icon {
                menu_item = menu_item.icon(icon);
            }
            if item.checked {
                menu_item = menu_item.child(div().ml_auto().child(app_icon(
                    AppIcon::Check,
                    IconSize::Xs,
                    IconTone::AccentPrimary,
                    theme,
                )));
            }
            group = group.child(menu_item);
        }

        let trigger = DropdownMenuTrigger::new(format!("{id}-filter-trigger")).child(
            div()
                .id(format!("{id}-filter-btn"))
                .size(px(28.0))
                .rounded(PresetRadius::FULL)
                .flex()
                .items_center()
                .justify_center()
                .cursor_pointer()
                .hover(|s| s.bg(theme.bg_elevated))
                .child(app_icon(
                    AppIcon::Filter,
                    IconSize::Sm,
                    IconTone::Muted,
                    theme,
                )),
        );

        let content = DropdownMenuContent::new()
            .side(PopoverSide::Bottom)
            .align(PopoverAlign::Start)
            .side_offset(6.0)
            .w(px(210.0))
            .theme(theme)
            .child(group);

        let dropdown = DropdownMenu::new(format!("{id}-filter-menu"))
            .open(menu_open)
            .on_open_change(cx.listener(|this, next, _, cx| {
                this.set_money_filter_menu_open(*next, cx);
            }))
            .trigger(trigger)
            .content(content);

        div()
            .id(id)
            .w_full()
            .h(px(40.0))
            .px(px(10.0))
            .rounded(PresetRadius::FULL)
            .bg(theme.bg_canvas)
            .border_1()
            .border_color(theme.border_subtle)
            .flex()
            .flex_row()
            .items_center()
            .gap(px(8.0))
            .child(dropdown)
            .child(
                div().flex_1().min_w_0().child(
                    Input::new(search_input)
                        .id(format!("{id}-input"))
                        .borderless(true)
                        .h(px(34.0))
                        .theme(theme),
                ),
            )
            .child(
                div()
                    .pr(px(4.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(app_icon(
                        AppIcon::Search,
                        IconSize::Sm,
                        IconTone::Muted,
                        theme,
                    )),
            )
    }
}
