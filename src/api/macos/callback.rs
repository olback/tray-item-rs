use objc2::{define_class, msg_send, rc::Retained, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::NSMenuItem;
use objc2_foundation::{NSObject, NSObjectProtocol};

pub(crate) struct CallbackState {
    cb: Box<dyn Fn() -> ()>,
}

impl CallbackState {
    fn run(&self) {
        (self.cb)();
    }
}

define_class!(
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = CallbackState]
    pub(crate) struct Callback;

    unsafe impl NSObjectProtocol for Callback {}

    impl Callback {
        #[unsafe(method(itemClicked:))]
        fn item_clicked(&self, sender: &NSMenuItem){
            self.ivars().run();
        }
    }
);

impl Callback {
    pub(crate) fn from(cb: Box<dyn Fn() -> ()>) -> Retained<Self> {
        let cbs = CallbackState { cb };

        let obj = Callback::alloc(
            MainThreadMarker::new()
                .expect("Menu Item creation should only be called in main thread"),
        )
        .set_ivars(cbs);
        unsafe {
            let obj: Retained<Self> = msg_send![super(obj), init];

            obj
        }
    }
}
