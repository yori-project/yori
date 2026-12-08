use super::Heard;
use crate::model::workspace::Note;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{Bool, NSObject, ProtocolObject};
use objc2::{AllocAnyThread, DefinedClass, define_class, msg_send};
use objc2_foundation::{NSArray, NSBundle, NSError, NSObjectProtocol, NSString};
use objc2_user_notifications::{
    UNAuthorizationOptions, UNMutableNotificationContent, UNNotification, UNNotificationPresentationOptions,
    UNNotificationRequest, UNNotificationResponse, UNUserNotificationCenter, UNUserNotificationCenterDelegate,
};
use std::sync::Arc;

/// Each notification's identifier: the model's number for it.
const PREFIX: &str = "yori-notification-";

fn identifier(id: u64) -> Retained<NSString> {
    NSString::from_str(&format!("{PREFIX}{id}"))
}

/// What the delegate keeps: where to tell what the desktop said.
struct Ivars {
    tell: Arc<dyn Fn(Heard) + Send + Sync>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements, and `Delegate`
    // doesn't implement Drop. The system may call it on any thread:
    // what it keeps is Send and Sync.
    #[unsafe(super = NSObject)]
    #[name = "YoriNotificationDelegate"]
    #[ivars = Ivars]
    struct Delegate;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: the signatures are the protocol's.
    unsafe impl UNUserNotificationCenterDelegate for Delegate {
        /// One arriving while the app is in front (another tab, so
        /// not viewed): shown all the same, as a banner and in the list.
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(
            &self,
            _center: &UNUserNotificationCenter,
            _notification: &UNNotification,
            handler: &block2::DynBlock<dyn Fn(UNNotificationPresentationOptions)>,
        ) {
            handler.call((UNNotificationPresentationOptions::Banner | UNNotificationPresentationOptions::List,));
        }

        /// The person clicked one.
        #[unsafe(method(userNotificationCenter:didReceiveNotificationResponse:withCompletionHandler:))]
        fn did_receive(
            &self,
            _center: &UNUserNotificationCenter,
            response: &UNNotificationResponse,
            handler: &block2::DynBlock<dyn Fn()>,
        ) {
            let name = response.notification().request().identifier().to_string();
            if let Some(id) = name.strip_prefix(PREFIX).and_then(|n| n.parse().ok()) {
                (self.ivars().tell)(Heard::Clicked { id, token: None });
            }
            handler.call(());
        }
    }
);

impl Delegate {
    fn new(tell: Arc<dyn Fn(Heard) + Send + Sync>) -> Retained<Delegate> {
        let this = Delegate::alloc().set_ivars(Ivars { tell });
        // SAFETY: NSObject's init, whose signature this is.
        unsafe { msg_send![super(this), init] }
    }
}

/// Whether the person lets the app show notifications.
enum Allowed {
    /// Not asked yet: asked the first time one would show.
    NotAsked,
    /// Asked; what would show meanwhile waits (the latest a terminal).
    Asking(Vec<(Note, Option<u64>)>),
    Yes,
    No,
}

/// The app's notification center and its delegate.
pub struct Center {
    center: Retained<UNUserNotificationCenter>,
    // Kept for as long as the center may call it (it holds it weakly).
    _delegate: Retained<Delegate>,
    allowed: Allowed,
    tell: Arc<dyn Fn(Heard) + Send + Sync>,
}

impl Center {
    /// The center, if this app may have one: only an app bundle may
    /// (asking for it outside one stops the process).
    pub fn new(tell: Arc<dyn Fn(Heard) + Send + Sync>) -> Result<Center, String> {
        if NSBundle::mainBundle().bundleIdentifier().is_none() {
            return Err("macOS gives notifications only to an installed app (Yori.app); this one runs \
                            outside it, so none show"
                .into());
        }
        let center = UNUserNotificationCenter::currentNotificationCenter();
        let delegate = Delegate::new(tell.clone());
        center.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
        Ok(Center { center, _delegate: delegate, allowed: Allowed::NotAsked, tell })
    }

    pub fn show(&mut self, note: &Note, replaces: Option<u64>) -> Result<(), String> {
        match &mut self.allowed {
            Allowed::Yes => {
                self.post(note, replaces);
                Ok(())
            }
            Allowed::No => Ok(()),
            Allowed::Asking(waiting) => {
                waiting.retain(|(n, _)| (&n.machine, &n.about) != (&note.machine, &note.about));
                waiting.push((note.clone(), replaces));
                Ok(())
            }
            Allowed::NotAsked => {
                self.allowed = Allowed::Asking(vec![(note.clone(), replaces)]);
                let tell = self.tell.clone();
                let answered = RcBlock::new(move |granted: Bool, _error: *mut NSError| {
                    tell(Heard::Allowed(granted.as_bool()));
                });
                self.center.requestAuthorizationWithOptions_completionHandler(UNAuthorizationOptions::Alert, &answered);
                Ok(())
            }
        }
    }

    /// The person answered (now or before): what waited shows, or
    /// none ever will.
    pub fn allowed(&mut self, yes: bool) -> Result<(), String> {
        let waiting = match std::mem::replace(&mut self.allowed, if yes { Allowed::Yes } else { Allowed::No }) {
            Allowed::Asking(waiting) => waiting,
            _ => Vec::new(),
        };
        if !yes {
            return Err("macOS doesn't let Yori show notifications (System Settings, Notifications), so \
                            only the sounds and the marks say when an agent needs you"
                .into());
        }
        for (note, replaces) in waiting {
            self.post(&note, replaces);
        }
        Ok(())
    }

    fn post(&self, note: &Note, replaces: Option<u64>) {
        if let Some(old) = replaces {
            self.remove(old);
        }
        let content = UNMutableNotificationContent::new();
        content.setTitle(&NSString::from_str(&note.title));
        content.setBody(&NSString::from_str(&note.body));
        let request =
            UNNotificationRequest::requestWithIdentifier_content_trigger(&identifier(note.id), &content, None);
        let tell = self.tell.clone();
        let added = RcBlock::new(move |error: *mut NSError| {
            // SAFETY: the framework passes a valid NSError or null.
            if let Some(error) = unsafe { error.as_ref() } {
                tell(Heard::Said(format!("macOS didn't show a notification: {}", error.localizedDescription())));
            }
        });
        self.center.addNotificationRequest_withCompletionHandler(&request, Some(&added));
    }

    pub fn withdraw(&mut self, id: u64) {
        // One waiting for the answer never shows.
        if let Allowed::Asking(waiting) = &mut self.allowed {
            waiting.retain(|(n, _)| n.id != id);
        }
        self.remove(id);
    }

    /// Take notification `id` away, shown or still to be.
    fn remove(&self, id: u64) {
        let ids = NSArray::from_retained_slice(&[identifier(id)]);
        self.center.removePendingNotificationRequestsWithIdentifiers(&ids);
        self.center.removeDeliveredNotificationsWithIdentifiers(&ids);
    }

    pub fn withdraw_all(&mut self) {
        if let Allowed::Asking(waiting) = &mut self.allowed {
            waiting.clear();
        }
        self.center.removeAllPendingNotificationRequests();
        self.center.removeAllDeliveredNotifications();
    }
}
