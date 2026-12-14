//! Desktop entry points for the browser extension, clipboard, file dialog and drops.
use super::*;
use std::path::PathBuf;

impl QuordleBot {
    pub(super) fn watch_imports(window: &Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(400))
                    .await;
                match this.read_with(cx, |s, _| s.busy) {
                    Ok(true) => continue,
                    Err(_) => break,
                    _ => {}
                }
                let Some(game) = bridge::take_inbox() else {
                    continue;
                };
                let _ = cx.update(|window, cx| {
                    window.activate_window();
                    let _ = this.update(cx, |s, cx| match game {
                        Ok(game) => s.import_game(game, cx),
                        Err(error) => s.import_error(error, cx),
                    });
                });
            }
        })
        .detach();
    }

    pub(super) fn import_game(&mut self, game: bridge::Game, cx: &mut Context<Self>) {
        self.editor = Editor::from_words(&game.guesses, &game.answers);
        self.go(Page::Entry);
        self.submit(cx);
        cx.notify();
    }

    fn import_error(&mut self, error: String, cx: &mut Context<Self>) {
        if self.page != Page::Entry {
            self.edit(true);
        }
        self.editor.error = error;
        cx.notify();
    }

    pub(super) fn paste(&mut self, cx: &mut Context<Self>) {
        if let Some(item) = cx.read_from_clipboard() {
            let text = item.text();
            if let Some(result) = text.as_deref().and_then(bridge::parse) {
                return match result {
                    Ok(game) => self.import_game(game, cx),
                    Err(error) => self.import_error(error, cx),
                };
            }
            for entry in item.into_entries() {
                if let ClipboardEntry::Image(image) = entry {
                    return self.scan(move || screenshot::scan_bytes(&image.bytes), cx);
                }
            }
            if let Some(text) = text {
                if self.page != Page::Entry {
                    self.edit(true);
                }
                self.editor.paste(&text);
                cx.notify();
                return;
            }
        }
        #[cfg(windows)]
        if let Some(bytes) = bridge::clipboard_bitmap() {
            return self.scan(move || screenshot::scan_bytes(&bytes), cx);
        }
        self.import_error(
            "Copy a screenshot with letters or a game from the extension first.".into(),
            cx,
        );
    }

    pub(super) fn choose_image(&self, cx: &mut Context<Self>) {
        let dialog = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: true,
            prompt: Some("Open screenshot".into()),
        });
        cx.spawn(async move |this, cx| {
            let result = dialog.await;
            let _ = this.update(cx, |s, cx| match result {
                Ok(Ok(Some(paths))) if !s.busy => s.open_images(&paths, cx),
                Ok(Err(_)) => s.import_error(
                    "Couldn’t open the file picker. Drop the image here instead.".into(),
                    cx,
                ),
                _ => {}
            });
        })
        .detach();
    }

    pub(super) fn open_images(&mut self, paths: &[PathBuf], cx: &mut Context<Self>) {
        if !(1..=2).contains(&paths.len()) {
            return self.import_error(
                "Choose the four boards and optionally the results panel.".into(),
                cx,
            );
        }
        let paths = paths.to_vec();
        self.scan(
            move || {
                let read = |path: &PathBuf| -> Result<screenshot::Scan, String> {
                    let info = path
                        .metadata()
                        .map_err(|_| "Couldn’t access this screenshot.")?;
                    if !info.is_file() || info.len() > 64 * 1024 * 1024 {
                        return Err("Choose an image file smaller than 64 MB.".into());
                    }
                    let bytes =
                        std::fs::read(path).map_err(|_| "Couldn’t read this screenshot.")?;
                    screenshot::scan_bytes(&bytes)
                };
                let scan = read(&paths[0])?;
                if paths.len() == 2 {
                    scan.pair(read(&paths[1])?)
                } else {
                    Ok(scan)
                }
            },
            cx,
        );
    }

    fn scan(
        &mut self,
        read: impl FnOnce() -> Result<screenshot::Scan, String> + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        self.busy = true;
        self.scanning = true;
        self.page_start = Instant::now();
        let job = cx.background_executor().spawn(async move { read() });
        cx.spawn(async move |this, cx| {
            let result = job.await;
            let _ = this.update(cx, |s, cx| {
                s.busy = false;
                s.scanning = false;
                match result {
                    Ok(scan) => {
                        if s.page != Page::Entry {
                            s.editor = Editor::default();
                        }
                        if let Err(error) = s.editor.add_scan(scan) {
                            return s.import_error(error, cx);
                        }
                        s.go(Page::Entry);
                        cx.notify();
                    }
                    Err(error) => s.import_error(error, cx),
                }
            });
        })
        .detach();
        cx.notify();
    }
}
