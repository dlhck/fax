//! The tile of a sender in the list: the logo of the domain, or else the initial on a color
//! that stays the same for the sender. A person of the user's own domain has the initial,
//! because one logo for all colleagues tells nothing.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use gpui_kit::prelude::FluentBuilder;
use gpui_kit::*;

use super::Fax;
use crate::logos;
use crate::mail_html;
use crate::theme::{self, Palette};

/// Requests that run at the same time.
const WORKERS: usize = 4;

#[derive(Default)]
pub(super) struct Logos {
    /// The logos by domain. Demo mode has them by address.
    images: HashMap<String, Arc<Image>>,
    asked: HashSet<String>,
}

impl Logos {
    pub(super) fn demo() -> Self {
        let images = crate::demo::logos().map(|(email, image)| (email.to_string(), Arc::new(image)));
        Self { images: images.into_iter().collect(), asked: HashSet::new() }
    }

    fn get(&self, email: &str) -> Option<Arc<Image>> {
        self.images.get(email).or_else(|| self.images.get(&logos::domain(email)?)).cloned()
    }
}

impl Fax {
    /// Load the logos of the listed senders that the session did not ask for yet.
    pub(super) fn load_logos(&mut self, cx: &mut Context<Self>) {
        let Some(session) = self.gmail.clone().filter(|_| self.fixture.is_none()) else {
            return;
        };
        let own = logos::domain(&self.me);
        let mut new = Vec::new();
        for thread in &self.threads {
            if let Some(domain) = logos::domain(&thread.last().from_email)
                && Some(&domain) != own.as_ref()
                && self.logos.asked.insert(domain.clone())
            {
                new.push(domain);
            }
        }
        if new.is_empty() {
            return;
        }
        let account = self.account;
        for domains in new.chunks(new.len().div_ceil(WORKERS)) {
            let (domains, session) = (domains.to_vec(), session.clone());
            cx.spawn(async move |this, cx| {
                for domain in domains {
                    let job = domain.clone();
                    let (bytes, new) = cx
                        .background_executor()
                        .spawn(async move {
                            match logos::saved(account, &job) {
                                Some(bytes) => (Some(bytes), false),
                                None => (logos::fetch(&job).ok(), true),
                            }
                        })
                        .await;
                    // Without an answer, the initial stays until the next start.
                    let Some(bytes) = bytes else { continue };
                    let current = this.update(cx, |this, cx| {
                        // Sign-out deleted the files, so an old session writes none.
                        if !this.gmail.as_ref().is_some_and(|gmail| Arc::ptr_eq(gmail, &session)) {
                            return false;
                        }
                        if new {
                            logos::save(account, &domain, &bytes);
                        }
                        if let Some(image) = logos::image(bytes) {
                            this.logos.images.insert(domain, Arc::new(image));
                            cx.notify();
                        }
                        true
                    });
                    if !current.unwrap_or(false) {
                        return;
                    }
                }
            })
            .detach();
        }
    }

    /// The tile of a sender with this name and address.
    pub(super) fn sender_tile(&self, name: &str, email: &str, size: Pixels, p: Palette) -> Div {
        let tile = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(size)
            .rounded(size * 0.25)
            .overflow_hidden();
        match self.logos.get(email) {
            // Many logos are dark on a transparent ground, so the ground is white in dark mode too.
            // The edge is over the logo, so that it does not show as a ring around a dark logo.
            Some(logo) => tile
                .relative()
                .bg(gpui_kit::white())
                .child(img(logo).size(size).rounded(size * 0.25))
                .child(div().absolute().inset_0().rounded(size * 0.25).border_1().border_color(p.border)),
            None => {
                let (fill, text) = p.tile(if email.is_empty() { name } else { email });
                tile.bg(fill)
                    .text_color(text)
                    .text_size(theme::TEXT_MICRO)
                    .when(size > px(24.), |tile| tile.text_size(theme::TEXT_MINI))
                    .font_weight(theme::WEIGHT_SEMIBOLD)
                    .child(mail_html::initial(name, email))
            }
        }
    }
}
