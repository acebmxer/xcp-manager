//! A picture of a VM's screen (Screenshot, in the console's icons and its Actions): a small window
//! with the picture, Copy (to this computer's clipboard) and Save as PNG. Only the VM's screen is
//! in it, not the app around it. It sends nothing to the VM, so View only doesn't stop it.

use crate::app::{dialog_body, dialog_button, dialog_buttons, dialog_window, Look};
use crate::theme::Pal;
use eframe::egui::{self, vec2, Key};
use std::path::Path;
use std::sync::Arc;

/// The most of the window the picture takes, in points; a bigger screen is shown smaller.
const SHOW: (f32, f32) = (640.0, 400.0);

/// What the window asks for.
pub enum ShotAction {
    None,
    Close,
    Copy,
    Save,
}

pub struct ShotDialog {
    /// The VM's screen as it was when the button was clicked.
    pub image: Arc<egui::ColorImage>,
    texture: egui::TextureHandle,
    /// The VM's name.
    pub vm: String,
    /// What the last Copy or Save did: whether it worked, and the words.
    pub note: Option<(bool, String)>,
    /// A Save dialog is open or writing.
    pub saving: bool,
}

impl ShotDialog {
    pub fn new(ctx: &egui::Context, image: egui::ColorImage, vm: String) -> ShotDialog {
        let texture = ctx.load_texture("vm-screenshot", image.clone(), egui::TextureOptions::LINEAR);
        ShotDialog { image: Arc::new(image), texture, vm, note: None, saving: false }
    }

    pub fn ui(&mut self, ctx: &egui::Context, pal: &Pal) -> ShotAction {
        let mut action = ShotAction::None;
        let [w, h] = self.image.size;
        // (in a short window the picture is smaller, so the buttons under it stay in view)
        let room = (ctx.screen_rect().height() - 260.0).clamp(120.0, SHOW.1);
        let scale = (SHOW.0 / w as f32).min(room / h as f32).min(1.0);
        let shown = vec2(w as f32 * scale, h as f32 * scale);
        dialog_window(ctx, &format!("Screenshot of {}", self.vm)).id(egui::Id::new("screenshot-dialog")).show(ctx, |ui| {
            ui.set_width(shown.x.max(420.0));
            ui.spacing_mut().item_spacing.y = 8.0;
            dialog_body(ui, ctx, |ui| {
            ui.vertical_centered(|ui| {
                ui.add(egui::Image::new((self.texture.id(), shown)).corner_radius(4.0));
            });
            ui.label(egui::RichText::new(format!("{} × {} pixels: the VM's screen only.", w, h)).size(12.5).color(pal.ink_soft));
            match &self.note {
                Some((ok, text)) => {
                    ui.add(egui::Label::new(egui::RichText::new(text).size(12.5).color(if *ok { pal.green } else { pal.red })).wrap());
                }
                None => {
                    ui.add_space(ui.text_style_height(&egui::TextStyle::Body) + ui.spacing().item_spacing.y - 8.0);
                }
            }
            });
            dialog_buttons(ui, |ui| {
                if dialog_button(ui, pal, "close", "Close", Look::Plain, true) || ui.input(|i| i.key_pressed(Key::Escape)) {
                    action = ShotAction::Close;
                }
                if dialog_button(ui, pal, "download", "Save as PNG…", Look::Plain, !self.saving) {
                    action = ShotAction::Save;
                }
                if dialog_button(ui, pal, "copy", "Copy", Look::Primary, true) {
                    action = ShotAction::Copy;
                }
            });
        });
        action
    }
}

/// Writes the picture to `path` as a PNG.
pub fn save_png(path: &Path, image: &egui::ColorImage) -> Result<(), String> {
    let [w, h] = image.size;
    let rgba = image::RgbaImage::from_raw(w as u32, h as u32, image.as_raw().to_vec()).ok_or("The picture has a size that can't be saved.")?;
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        let _ = std::fs::create_dir_all(dir);
    }
    rgba.save_with_format(path, image::ImageFormat::Png).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A PNG written from a picture reads back as the same picture.
    #[test]
    fn a_saved_picture_reads_back_the_same() {
        let img = egui::ColorImage::from_rgba_unmultiplied([3, 2], &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255]);
        let dir = std::env::temp_dir().join(format!("xcpm-shot-{}", std::process::id()));
        let path = dir.join("a").join("b.png");
        save_png(&path, &img).unwrap();
        let back = image::open(&path).unwrap().to_rgba8();
        assert_eq!((back.width(), back.height()), (3, 2));
        assert_eq!(back.as_raw().as_slice(), img.as_raw());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// A picture with no pixels can't be saved, and says so instead of writing a broken file.
    #[test]
    fn an_empty_picture_isnt_written() {
        let dir = std::env::temp_dir().join(format!("xcpm-shot-empty-{}", std::process::id()));
        let img = egui::ColorImage { size: [4, 4], source_size: egui::vec2(4.0, 4.0), pixels: vec![] };
        assert!(save_png(&dir.join("x.png"), &img).is_err());
        assert!(!dir.join("x.png").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
