//! What kind of app is in front, told from its package and name.

use crate::pilot::hands::Screen;

fn package_has(screen: &Screen, parts: &[&str]) -> bool {
    let p = screen.package.to_lowercase();
    parts.iter().any(|part| p.contains(part))
}

/// Password managers and authenticators, by package or by name.
pub fn is_vault_name(name: &str) -> bool {
    let n = name.to_lowercase().replace([' ', '.', '-'], "");
    [
        "bitwarden",
        "lastpass",
        "1password",
        "onepassword",
        "keepass",
        "authenticator",
        "authy",
        "enpass",
        "dashlane",
        "nordpass",
        "protonpass",
        "androidpass",
        "passwordmanager",
        "passwordsafe",
        "keepersecurity",
        "azureauth",
    ]
    .iter()
    .any(|v| n.contains(v))
}

pub fn is_vault(screen: &Screen) -> bool {
    is_vault_name(&screen.package) || is_vault_name(&screen.app)
}

/// Banking, payment and wallet apps.
pub fn is_money(screen: &Screen) -> bool {
    let named = screen.app.to_lowercase();
    let by_name = named.split_whitespace().any(|w| {
        matches!(
            w,
            "pay" | "upi" | "wallet" | "bank" | "banking" | "yono" | "bhim"
        )
    }) || ["bank", "paytm", "phonepe", "gpay", "paypal"]
        .iter()
        .any(|w| named.contains(w));
    by_name
        || package_has(
            screen,
            &[
                "paisa",
                "paytm",
                "phonepe",
                "upiapp",
                "bhim",
                "paypal",
                "mobikwik",
                "freecharge",
                "payzapp",
                "bank",
                "wallet",
                "com.sbi",
                "icici",
                "hdfc",
                "kotak",
                "com.axis",
                "dreamplug",
                "venmo",
                "squareup.cash",
                "revolut",
                "transferwise",
            ],
        )
}

/// Apps where pressing a button sends words to other people.
pub fn is_messenger(screen: &Screen) -> bool {
    package_has(
        screen,
        &[
            "whatsapp",
            "telegram",
            "thoughtcrime",
            "facebook.orca",
            "facebook.katana",
            "instagram",
            "messaging",
            ".mms",
            "com.google.android.gm",
            "outlook",
            "email",
            "slack",
            "discord",
            "snapchat",
            "linkedin",
            "twitter",
            "teams",
            "viber",
            "imo.android",
        ],
    )
}

/// The system's settings and installer, where the phone's protections live.
pub fn is_system(screen: &Screen) -> bool {
    package_has(
        screen,
        &["settings", "packageinstaller", "permissioncontroller"],
    )
}

pub fn is_store(screen: &Screen) -> bool {
    package_has(screen, &["com.android.vending", "packageinstaller"])
}
