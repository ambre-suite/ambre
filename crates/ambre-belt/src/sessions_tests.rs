use super::*;

use std::sync::Arc;

use crate::relay::Relay;

/// `CHROME-678`, `CHROME-679`, `CHROME-680`: a device lists the other device
/// of its account under a name a person knows, and ends it. The page of the
/// ended device locks with no action there, and says why. The device that
/// ended it stays signed in.
#[tokio::test(flavor = "multi_thread")]
#[cfg_attr(
    not(feature = "browser"),
    ignore = "needs a build, chromedriver and the services; run just test-browser"
)]
async fn a_device_ended_from_another_locks_and_says_why() {
    let name = format!("belt-{}", uuid::Uuid::new_v4());
    let laptop = Page::home(Arc::new(Relay::start().await)).await;
    laptop.sign_in(&name).await;
    let phone = Page::home(laptop.relay()).await;
    phone.sign_in(&name).await;

    open_settings(&laptop).await;
    let devices = wait_devices(&laptop, 2).await;
    assert!(
        devices.iter().all(|device| device.ends_with("on Linux")),
        "each browser named itself: {devices:?}"
    );

    follow(&laptop, ".ambre-settings-session button").await;
    follow(&laptop, ".ambre-end-session .ambre-btn-danger").await;
    phone
        .browser
        .wait_for(
            "the page of the ended device",
            "const n = document.querySelector('.ambre-signin-ended'); \
             return !!n && n.textContent.includes('from another of your devices');",
            STEP,
        )
        .await;
    wait_devices(&laptop, 1).await;
    laptop
        .browser
        .wait_for(
            "the home of the device that ended the other",
            "return !!document.querySelector('.ambre-home');",
            STEP,
        )
        .await;
}
