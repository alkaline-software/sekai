//! Files: how a file that shows two ways opens, whether the files open at
//! the last quit come back, the check on a person's writing, and the form a
//! language is put in as it is saved.

use super::*;

impl Shell {
    pub(super) fn files_rows(&mut self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        use sekai_core::{check, format};
        let theme = cx.theme().clone();
        let dark = theme.mode.is_dark();
        let app = self.cfg.app.clone();
        let opens = div().w(CONTROL_W).child(self.motion.segmented(
            "file-view",
            vec![("rendered", "icons/eye.svg", t("Rendered").into()), ("raw", "icons/file-code.svg", t("Raw").into())],
            if app.file_view == "raw" { "raw" } else { "rendered" },
            true,
            Rc::new(|this: &mut Self, key, _, cx| this.change(|c| c.app.file_view = key.to_string(), cx)),
            cx,
        ));
        let reopen = self.motion.switch("reopen", app.reopen, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.reopen = on, cx)), cx);
        let checks = self.motion.switch("check-writing", app.check_writing, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.check_writing = on, cx)), cx);
        let formats = self.motion.switch("format-on-save", app.format_on_save, Rc::new(|this: &mut Self, on, _, cx| this.change(|c| c.app.format_on_save = on, cx)), cx);
        let language = check::LANGUAGES.iter().find(|(key, _)| *key == app.writing_language).map_or("English (US)", |(_, name)| name);
        // Dim and deaf with the check off, in its place.
        let language = self.drop_control("writing-language", t(language).into(), None, app.check_writing, cx);
        let languages: Vec<AnyElement> = format::LANGS
            .chunks(2)
            .map(|pair| {
                let mut row = h_flex().w_full();
                for (ix, lang) in pair.iter().enumerate() {
                    let on = app.format_langs.iter().any(|l| l == lang.key);
                    let key = lang.key;
                    let switch = self.motion.switch(
                        lang.key,
                        on,
                        Rc::new(move |this: &mut Self, on, _, cx| {
                            this.change(
                                |c| {
                                    c.app.format_langs.retain(|l| l != key);
                                    if on {
                                        c.app.format_langs.push(key.to_string());
                                    }
                                },
                                cx,
                            )
                        }),
                        cx,
                    );
                    row = row.child(
                        h_flex()
                            .flex_1()
                            .min_w_0()
                            .h(px(40.))
                            .px(px(14.))
                            .gap(px(9.))
                            .items_center()
                            .when(ix > 0, |d| d.border_l_1().border_color(theme.border))
                            .child(img(crate::file_icons::path(lang.file, false, false, dark)).size(px(16.)).flex_shrink_0())
                            .child(h_flex().flex_1().min_w_0().gap(px(7.)).items_baseline().child(div().flex_shrink_0().text_size(px(13.)).child(lang.name)).child(div().min_w_0().truncate().text_size(px(11.5)).text_color(theme.muted_foreground).child(lang.by)))
                            .child(switch),
                    );
                }
                row.when(pair.len() == 1, |d| d.child(div().flex_1().min_w_0().h(px(40.)).px(px(14.)).border_l_1().border_color(theme.border))).into_any_element()
            })
            .collect();
        vec![
            group(None, None, vec![line(t("Open as").into(), None, opens.into_any_element(), &theme), line(t("Reopen files from last time").into(), None, reopen, &theme)], &theme),
            group(Some(t("Writing").into()), None, vec![line(t("Check spelling and grammar").into(), None, checks, &theme), line(t("Language").into(), None, language, &theme)], &theme),
            div().child(group(Some(t("Format on save").into()), Some(formats), languages, &theme)).when(!app.format_on_save, |d| d.child(div())).opacity(if app.format_on_save { 1. } else { 0.75 }).into_any_element(),
        ]
    }

    pub(super) fn writing_languages(&self) -> Vec<Entry> {
        sekai_core::check::LANGUAGES.iter().map(|(key, name)| Entry::Choice { id: (*key).into(), icon: "icons/globe.svg", label: t(name).into(), picture: false, chosen: self.cfg.app.writing_language == *key }).collect()
    }
}
