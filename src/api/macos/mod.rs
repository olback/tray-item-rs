use crate::api::macos::callback::Callback;

use {
    crate::{IconSource, TIError},
    objc2::AnyThread,
    objc2_foundation::{NSAutoreleasePool, NSData, NSSize, NSString},
    std::thread::JoinHandle,
};

use objc2::{rc::Retained, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{NSApp, NSImage, NSMenu, NSMenuItem, NSRunningApplication, NSStatusBar};

mod callback;

fn get_icon_image(icon: IconSource) -> Option<Retained<NSImage>> {
    match icon {
        IconSource::Resource(_) => {
            let icon = icon.as_str();
            let icon = Some(icon).filter(|icon| !icon.is_empty());
            icon.map(|icon_name| {
                let icon_name = NSString::from_str(icon_name);
                NSImage::imageNamed(&icon_name).expect("Invalid image name")
            })
        }
        IconSource::Data {
            height,
            width,
            data,
        } => {
            let data = NSData::from_vec(data);
            let image = NSImage::initWithData(NSImage::alloc(), &data).unwrap();
            let new_size = if width != 0 && height != 0 {
                let icon_height: f64 = 18.0;
                let icon_width: f64 = (width as f64) / (height as f64 / icon_height);
                NSSize::new(icon_width, icon_height)
            } else {
                NSSize::new(18.0, 18.0)
            };
            image.setSize(new_size);
            Some(image)
        }
    }
}

pub struct TrayItemMacOS {
    name: String,
    menu: Retained<NSMenu>,
    _pool: Retained<NSAutoreleasePool>,
    icon: Option<Retained<NSImage>>,
    main_thread: Option<JoinHandle<()>>,
    callbacks: Vec<Retained<Callback>>,
}

impl TrayItemMacOS {
    pub fn new(title: &str, icon: IconSource) -> Result<Self, TIError> {
        let t = unsafe {
            let pool = NSAutoreleasePool::new();

            TrayItemMacOS {
                name: title.to_string(),
                _pool: pool,
                icon: get_icon_image(icon),
                menu: NSMenu::new(MainThreadMarker::new().expect("Not on mainthread")),
                main_thread: None,
                callbacks: vec![],
            }
        };
        Ok(t)
    }

    pub fn set_icon(&mut self, icon: IconSource) -> Result<(), TIError> {
        self.icon = get_icon_image(icon);
        Ok(())
    }

    pub fn set_icon_template(&mut self, icon: &str) -> Result<(), TIError> {
        let icon_name = NSString::from_str(icon);
        let image = NSImage::imageNamed(&icon_name).unwrap();
        // let _: () = msg_send![image, setTemplate: YES];
        image.setTemplate(true);
        self.icon = Some(image);
        Ok(())
    }

    pub fn add_label(&mut self, label: &str) -> Result<(), TIError> {
        unsafe {
            let no_key = NSString::from_str("");
            let itemtitle = NSString::from_str(label);
            let action = objc2::sel!(itemClicked:);
            let item = NSMenuItem::alloc(
                MainThreadMarker::new().expect("Labels should only be added in the main thread"),
            );
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                item,
                &itemtitle,
                Some(action),
                &no_key,
            );
            // .initWithTitle_action_keyEquivalent_(itemtitle, action, no_key);
            // let _: () = msg_send![item, setTitle: itemtitle];

            NSMenu::addItem(&self.menu, &item);
        }

        Ok(())
    }

    pub fn add_menu_item<F>(&mut self, label: &str, cb: F) -> Result<(), TIError>
    where
        F: Fn() -> () + Send + 'static,
    {
        let cb_obj = Callback::from(Box::new(cb));

        unsafe {
            let no_key = NSString::from_str(""); // TODO want this eventually
            let itemtitle = NSString::from_str(label);
            let action = objc2::sel!(itemClicked:);
            let item = NSMenuItem::alloc(
                MainThreadMarker::new()
                    .expect("Menu items should only be added on the main thread"),
            );
            let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                item,
                &itemtitle,
                Some(action),
                &no_key,
            );
            item.setTarget(Some(&cb_obj));
            // let _: () = msg_send![item, setTarget: cb_obj];

            NSMenu::addItem(&self.menu, &item);
            self.callbacks.push(cb_obj);
        }

        Ok(())
    }

    // private

    pub fn add_quit_item(&mut self, label: &str) {
        unsafe {
            let no_key = NSString::from_str("");
            let pref_item = NSString::from_str(label);
            let pref_action = objc2::sel!(terminate:);
            let menuitem = NSMenuItem::alloc(
                MainThreadMarker::new()
                    .expect("Adding Quit item should only be done on main thread"),
            );
            let menuitem = NSMenuItem::initWithTitle_action_keyEquivalent(
                menuitem,
                &pref_item,
                Some(pref_action),
                &no_key,
            );

            self.menu.addItem(&menuitem);
        }
    }

    pub fn display(&mut self) {
        let app = NSApp(
            MainThreadMarker::new().expect("Dislay should only be called on the main thread"),
        );
        app.activate();

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(-1.0);
        let title = NSString::from_str(&self.name);
        if let Some(icon) = &self.icon {
            item.button(
                MainThreadMarker::new().expect("Icon setting should be only on main thread"),
            )
            .map(|x| x.setImage(Some(&icon)));
            // let _: () = msg_send![item, setImage: icon];
        } else {
            item.setTitle(Some(&title));
        }
        item.setMenu(Some(&self.menu));

        let current_app = NSRunningApplication::currentApplication();

        current_app
            .activateWithOptions(objc2_app_kit::NSApplicationActivationOptions::ActivateAllWindows);

        app.run();
    }
}

impl Drop for TrayItemMacOS {
    fn drop(&mut self) {
        match self.main_thread.take() {
            Some(t) => t.join(),
            None => Ok(()),
        }
        .unwrap()
    }
}
