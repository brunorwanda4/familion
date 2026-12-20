use gpui_kit::Context;
use uuid::Uuid;

use crate::RootView;
use crate::state::{MemberTxFilter, Screen};

impl RootView {
    pub fn open_member_detail(&mut self, member_user_id: Uuid, cx: &mut Context<Self>) {
        let return_screen = self.state.current_screen;
        self.select_screen(Screen::Members, cx);
        self.state.member_detail_return_screen = Some(return_screen);
        self.state.selected_member_id = Some(member_user_id);
        self.state.member_detail_tx_filter = MemberTxFilter::All;
        cx.notify();
    }

    pub fn close_member_detail(&mut self, cx: &mut Context<Self>) {
        let return_screen = self
            .state
            .member_detail_return_screen
            .take()
            .filter(|s| s.requires_auth())
            .unwrap_or(Screen::Members);
        self.state.selected_member_id = None;
        self.state.member_detail_tx_filter = MemberTxFilter::All;
        self.select_screen(return_screen, cx);
    }

    pub fn set_member_detail_tx_filter(&mut self, filter: MemberTxFilter, cx: &mut Context<Self>) {
        if self.state.member_detail_tx_filter != filter {
            self.state.member_detail_tx_filter = filter;
            cx.notify();
        }
    }
}
