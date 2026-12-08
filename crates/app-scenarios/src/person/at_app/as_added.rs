//! The app as a person's client of a kind the app's end adds
//! ([`AddedClient`]): each step every person takes that an
//! app person takes in the app, and the app's evidence for the report.

use crate::app::App;
use crate::person::at_app::expectations::AppExpecting as _;
use crate::person::at_app::pins::AppPinning as _;
use crate::person::at_app::share::Sharing as _;
use crate::person::at_app::terminal_steps::InTheAppsPanes as _;
use crate::person::at_app::typing::AppTyping as _;
use anyhow::Result;
use futures_util::future::BoxFuture;
use std::sync::Arc;
use yori_scenario::{AddedClient, AppRecord, ClientKind, Expect, Machine, Person, PinDrag, Terminal};

/// An app person's app.
pub(crate) struct AppClient(pub(crate) Arc<App>);

impl AddedClient for AppClient {
    fn called(&self) -> &'static str {
        "the app"
    }

    fn opens_session<'a>(&'a self, p: &'a Person, t: &'a Terminal) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_opens_session(t))
    }

    fn types<'a>(&'a self, p: &'a Person, t: &'a Terminal, text: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_types(t, text))
    }

    fn takes<'a>(&'a self, p: &'a Person, t: &'a Terminal) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_takes(t))
    }

    fn hands_back<'a>(&'a self, p: &'a Person, t: &'a Terminal) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_hands_back(t))
    }

    fn drives<'a>(&self, p: &'a Person, t: &Terminal) -> Expect<'a> {
        p.app_drives(t)
    }

    fn is_watching<'a>(&self, p: &'a Person, t: &Terminal) -> Expect<'a> {
        p.app_is_watching(t)
    }

    fn sees_driver<'a>(&self, p: &'a Person, t: &Terminal, driver: &Person) -> Expect<'a> {
        p.app_sees_driver(t, driver)
    }

    fn sees<'a>(&self, p: &'a Person, t: &Terminal, text: &str) -> Expect<'a> {
        p.app_sees(t, text)
    }

    fn pins<'a>(&'a self, p: &'a Person, machine: &'a Machine, folder: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_pins(machine, folder))
    }

    fn drags_pin_onto<'a>(&'a self, p: &'a Person, drag: PinDrag<'a>) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.app_drags_pin_onto(drag.machine, drag.folder, drag.onto))
    }

    fn answers_the_join<'a>(&'a self, p: &'a Person, joiner: &'a str, digits: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(p.answers_the_join_in_the_app(joiner, digits))
    }

    fn record(&self) -> (ClientKind, Option<AppRecord>) {
        (ClientKind::App, Some(self.0.record()))
    }

    fn close(&self) -> BoxFuture<'_, ()> {
        Box::pin(self.0.close())
    }

    fn kill(&self) {
        self.0.kill();
    }

    fn keep_evidence(&self) -> BoxFuture<'_, ()> {
        Box::pin(self.0.keep_evidence())
    }
}
