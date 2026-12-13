# Client application surface and store policy -- evidence base

Repository: E:\gh\uvo
Date compiled: 2026-12-13
Scope: what a user of a private-cash system needs from a client, the per-platform
native stacks and their distribution/network/crypto constraints, the published
store policies that govern crypto wallets and privacy software, the publishing
mechanics that are easy to underestimate, and the precedents for open-source
privacy-coin wallets already shipped (or removed) on those stores.
This is an evidence base, not a recommendation. Every store/policy claim carries a
URL, the section name/number and a date. Secondary reporting is labelled as such.

## How to read this document

- **[VERIFIED]** = the statement was read on the store's / platform's own page in
  this pass (see Sources for the exact URL).
- **[ASSUMED]** = inferred, from secondary reporting (news, Wikipedia, vendor
  blogs), or from general platform knowledge that was NOT re-read on an official
  page in this pass. Treat as a lead to confirm, not a fact.
- Policy text changes without notice. The store pages below are living documents;
  the date shown is the version that was read. Re-read before relying on it.

Currency note: nothing here concerns the UVO specification or its invariants.
This describes an external client/front-end surface that would sit ON TOP of a
deployed network; the repository itself ships no token, no network and no custody
(per AGENTS.md).

---

## 1. What a user of a private cash system actually needs

A private-cash client is not one program. It is a set of components, and only a
subset fits a phone. The table separates the parts a handheld can carry from the
parts that are heavyweight and belong on a desktop or a server.

| # | Component | What it is | Carryable on a phone? | Notes |
|---|-----------|-----------|-----------------------|-------|
| 1 | Wallet + key material | Generates, stores and uses the signing keys | Yes, if keys live in the OS keystore/secure element | The single hardest thing to keep safe on a general-purpose OS |
| 2 | Chain sync without leaking | Learns the user's balance/history without telling a third party who they are | Yes, but only light-client style | Full verification is the privacy-vs-weight trade-off (below) |
| 3 | Node, or a remote-node choice | Either runs a node, or points at one the user trusts | No (node = heavyweight); Yes (remote-node pointer) | A full node on a phone is not realistic (storage, bandwidth, battery) |
| 4 | Hardware-wallet support | Signs on a separate device over USB/NFC/Bluetooth | Yes (as a bridge to the device) | Needs USB/Bluetooth/NFC entitlements on each OS |
| 5 | Backup / restore | Seed phrase, encrypted state file, or both | Yes | Must not depend on a vendor server |
| 6 | Payment requests | Encode "pay this address this amount" as a QR / URI / NFC tag | Yes | Needs platform camera/NFC and a URI scheme |
| 7 | Coin control | User selects which outputs to spend | Yes (UI feature) | The main user-facing privacy lever after sync |

### 1.1 Heavyweight vs phone-carryable

- **Full node = heavyweight (desktop/server class).** A fully verifying node
  stores the whole ledger, needs continuous network and disk, and cannot be kept
  alive on iOS/Android under the background-execution rules in section 2
  (Apple background tasks are opportunistic and minutes-long; Android kills
  background services when the app is idle -- see 2.4 and 2.5). Desktop is the
  natural home for a node; a phone should choose between a REMOTE node it trusts
  and a LIGHT client.
- **Light client = phone-carryable, but the classic light-client sync leaks
  privacy** (the server learns which addresses the client is interested in). A
  private-cash design therefore tends to need one of: a user-run node the phone
  talks to (leaks to nobody the user did not choose), a private information
  retrieval scheme, or traffic routed through an anonymity network (e.g. Tor) to
  a remote node. This is the central client-design tension and is a networking
  choice, so it collides with the platform rules in section 2.
- **The wallet + keys + payment requests + coin control are phone-sized** and are
  what the store policies in section 3 actually regulate.

---

## 2. Per-platform stacks and their constraints

For each target: the mainstream native stack, what distribution requires, and any
platform rule that touches cryptography, networking or background execution.

### 2.1 Windows

- **Mainstream stack:** WinUI 3 / Windows App SDK (modern), WPF / WinForms
  (legacy .NET desktop), or raw Win32. Cross-platform shells (Tauri, Electron)
  are common where the same UI ships elsewhere.
- **Distribution:** Microsoft Store accepts MSIX (recommended, "MSIX submission")
  or an MSI/EXE installer ("MSI/EXE submission");
  **[VERIFIED]** -- Microsoft, "Packaging overview", section "Choose by
  scenario" (page updated 2026-08-29),
  https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/packaging/ .
  A packaged app has "package identity" in a lightweight container ("MSIX
  containerization", file-system/registry virtualisation);
  **[VERIFIED]** -- Microsoft, "What is MSIX?", section "Key features" and
  "Inside an MSIX package" (updated 2026-12-08),
  https://learn.microsoft.com/en-us/windows/msix/overview .
- **Code signing:** if you publish through the Store, "Code signing is handled
  free by the Store"; for a direct (non-Store) download a "CA-trusted certificate
  is required", with "Azure Artifact Signing (formerly Trusted Signing)" named as
  the recommended lower-cost option;
  **[VERIFIED]** -- same Microsoft "Packaging overview" page, "Choose by
  scenario" rows (updated 2026-08-29).
- **Crypto/networking rule that bites:** MSIX has no ban on arbitrary sockets,
  but Store policy requires a **company account** for a wallet that initiates
  transactions or holds keys (see 3.3).

### 2.2 Linux

- **Mainstream stack:** GTK 4 / libadwaita (GNOME) or Qt 6 (KDE and cross-desktop),
  plus Electron/Tauri for web-stack reuse. No single "store" dominates.
- **Distribution channels:** Flatpak via Flathub (the closest thing to a curated
  store), Snap Store, and native .deb/.rpm/AppImage. There is no signing gate as
  strict as Apple/Windows; integrity is per-distribution.
- **Flathub rules that directly affect a crypto client:**
  - **Sandbox / minimal permissions:** "Static permissions must be kept to an
    absolute minimum. Applications should rely on XDG Portals";
    **[VERIFIED]** -- Flathub "Requirements", section "Permissions" (undated,
    accessed 2026-12-13),
    https://docs.flathub.org/docs/for-app-authors/requirements .
  - **No network during build:** "There is no network access during the build
    process", and all dependencies must be listed as sources;
    **[VERIFIED]** -- same page, section "No network access during build".
  - **Build from source:** "All source available submissions must be built
    entirely from source code";
    **[VERIFIED]** -- same page, section "Building from source".
  - **Security design:** apps that "disabling or bypassing security mechanisms,
    using insecure cryptographic practices" are rejected;
    **[VERIFIED]** -- same page, section "Software design and distribution
    policy".
  - **Development history:** apps must show "a meaningful history of development
    or existence" and are rejected if they "have only existed for a very short
    period of time";
    **[VERIFIED]** -- same page, section "Insufficient development history".
    This is the rule that most often delays a brand-new project.

### 2.3 macOS

- **Mainstream stack:** SwiftUI (modern) / AppKit (traditional) in Swift;
  Electron/Tauri for reused web UI.
- **Distribution:**
  - **Outside the App Store (direct download):** must be signed with a
    "Developer ID" certificate, have the Hardened Runtime enabled and a secure
    timestamp, and be **notarised** by the Apple notary service; software built
    after 2019-06-01 and distributed with Developer ID "must be notarized to
    run";
    **[VERIFIED]** -- Apple, "Notarizing macOS software before distribution",
    section "Prepare your software for notarization" and the closing Important
    note (undated, accessed 2026-12-13),
    https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution .
  - **Mac App Store:** "you must enable the App Sandbox capability";
    **[VERIFIED]** -- Apple, "App Sandbox", "Overview" (undated, accessed
    2026-12-13), https://developer.apple.com/documentation/security/app-sandbox .
  - **Sandbox network/hardware entitlements:** outgoing connections need the
    `com.apple.security.network.client` entitlement, incoming needs
    `com.apple.security.network.server`; USB needs
    `com.apple.security.device.usb`; Bluetooth needs
    `com.apple.security.device.bluetooth`;
    **[VERIFIED]** -- same "App Sandbox" page, sections "Network" and
    "Hardware". A hardware-wallet bridge driven over USB/Bluetooth is therefore
    an explicit, reviewable entitlement, not a given.

### 2.4 Android

- **Mainstream stack:** Kotlin + Jetpack Compose (Compose is the recommended UI
  toolkit); the same Kotlin/Compose code serves phone, Wear OS and TV.
- **Distribution:** Google Play requires the **Android App Bundle (AAB)** --
  "From August 2021, new apps are required to publish with the Android App
  Bundle"; Google Play generates and signs the per-device APKs (Play App
  Signing);
  **[VERIFIED]** -- Android, "Android App Bundle", Important note and
  "Compressed download size restriction" (undated, accessed 2026-12-13),
  https://developer.android.com/guide/app-bundle .
- **Background networking is the main platform constraint:**
  - Since Android 8.0 (API 26), an idle background app's services are stopped
    ("the system stops the app's background services"), and manifest-registered
    implicit broadcasts are largely disallowed; the recommended replacement is
    scheduled work (JobScheduler/WorkManager);
    **[VERIFIED]** -- Android, "Background execution limits", sections
    "Background Service Limitations" and "Broadcast Limitations" (undated,
    accessed 2026-12-13),
    https://developer.android.com/about/versions/oreo/background .
  - Since Android 12 (API 31), an app cannot start a foreground service from the
    background except in enumerated exemptions, and a foreground service that
    needs while-in-use permissions cannot be created while backgrounded;
    **[VERIFIED]** -- Android, "Restrictions on starting foreground services",
    sections "Exemptions..." and the leading summary (undated, accessed
    2026-12-13),
    https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start .
  - Result for a private-cash client: it cannot silently keep a node or a
    sync loop alive. Sync must be user-initiated, or a bounded foreground
    service with a declared FGS type, or a push-triggered job.
- **Play policy on code and self-update (relevant to any bundled updater/node):**
  an app "may not modify, replace, or update itself" outside Play, and "may not
  download executable code (such as dex, JAR, .so files) from a source other than
  Google Play";
  **[VERIFIED]** -- Google Play, "Device and Network Abuse", section "Full
  Policy" (undated, accessed 2026-12-13),
  https://support.google.com/googleplay/android-developer/answer/9888379 .
  A downloadable node or plugin must ship inside the bundle, not be fetched.
- **Target API level:** from 2026-08-31, new apps and updates must target
  Android 16 (API 36);
  **[VERIFIED]** -- Google Play, "Target API level requirements for Google Play
  apps", summary (undated, accessed 2026-12-13),
  https://support.google.com/googleplay/android-developer/answer/11926878 .

### 2.5 iOS

- **Mainstream stack:** Swift + SwiftUI (or UIKit). No alternate runtime; WebKit
  is mandated for in-app web content.
- **Distribution:** App Store only (with narrow EU alternative-marketplace /
  web-distribution exceptions). Requires App Review and a paid developer program
  membership (see 4).
- **Background execution is severely limited:** background work goes through the
  Background Tasks framework (`BGTaskScheduler`, `BGAppRefreshTask`,
  `BGProcessingTask`); tasks are "minutes to complete", scheduler-controlled and
  opportunistic -- not a persistent daemon;
  **[VERIFIED]** -- Apple, "Background Tasks", "Overview" (undated, accessed
  2026-12-13), https://developer.apple.com/documentation/backgroundtasks .
  A node or always-on sync loop cannot live on iOS. Correct.
- **Cryptography / networking rule that bites -- App Transport Security (ATS):**
  ATS "requires that network connections made by your app are secured by the
  Transport Layer Security (TLS) protocol using reliable certificates and
  ciphers", with a minimum of TLS 1.2, AES-128/256 and ECDHE perfect forward
  secrecy; cleartext HTTP is blocked unless an explicit, justified exception is
  declared in Info.plist (and some exceptions trigger extra App Review);
  **[VERIFIED]** -- Apple, "Preventing Insecure Network Connections", "Overview"
  sections "Ensure the Network Server Meets Minimum Requirements" and "Provide
  Justification for Exceptions" (undated, accessed 2026-12-13),
  https://developer.apple.com/documentation/security/preventing-insecure-network-connections .
  A client that talks to a user's own node over plain HTTP/TCP on the LAN needs
  either a TLS-terminating node or an ATS exception that must be justified to
  Apple.
- **Cryptography export compliance:** an app that uses encryption is "considered
  an export of encryption software" and is subject to U.S. export rules
  regardless of where the developer is based; the app declares this via
  `ITSAppUsesNonExemptEncryption` (and may need an export-compliance code);
  **[VERIFIED]** -- Apple, "Complying with Encryption Export Regulations",
  "Overview" (undated, accessed 2026-12-13),
  https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations .
  A post-quantum crypto client is squarely in scope.

### 2.6 Wear OS

- **Mainstream stack:** Kotlin + Compose for Wear OS; same APK/AAB pipeline as
  phone.
- **Distribution/config rules:** the manifest must declare
  `<uses-feature android:name="android.hardware.type.watch" />`, and the app must
  declare itself **standalone** (`com.google.android.wearable.standalone = true`)
  or **non-standalone**; "Google validates the accuracy of an app's standalone
  status during app serving", and non-standalone apps are hidden from untethered
  watches;
  **[VERIFIED]** -- Android, "Create apps for Wear OS", sections "Define an app
  as a Wear OS app" and "Identify an app as standalone or non-standalone"
  (undated, accessed 2026-12-13),
  https://developer.android.com/training/wearables/apps/standalone-apps .
- **Networking ceiling:** over Bluetooth LE to a phone the usable bandwidth "might
  be only 4 kilobytes per second", so a watch client must be a signer/UI, not a
  sync engine;
  **[VERIFIED]** -- same page, section "Obtain only necessary data".
- **Target level:** new Wear OS apps must target API 35 from 2026-08-31
  **[VERIFIED]** -- Google Play "Target API level requirements", "Wear OS app
  requirements".

### 2.7 Android TV

- **Mainstream stack:** Kotlin + Compose for TV (`androidx.tv.*`) or the older
  Leanback toolkit; "Compose is the recommended way to build apps for Android TV
  OS";
  **[VERIFIED]** -- Android, "Get started with TV apps", section "Build an app
  for Android TV OS" (undated, accessed 2026-12-13),
  https://developer.android.com/training/tv/start/start .
- **Distribution/config rules that make it remote-only:**
  - must declare a `LEANBACK_LAUNCHER` intent-filter or "it's not visible to
    users running Google Play on TV devices";
  - must declare `android.hardware.touchscreen` as not required, or "your app
    doesn't appear in Google Play on TV devices";
  - UI must be navigable "using a remote control from 10 feet away";
  - needs a banner (xhdpi, 320x180, text baked in) per localisation;
  **[VERIFIED]** -- same page, sections "Declare a TV activity", "Declare
  touchscreen not required", "Provide a home screen icon and banner".
  A TV client is therefore a remote-only, banner-and-focus UI: it cannot assume a
  keyboard, touch or a browser for entering a seed phrase.
- **TV apps must be published as App Bundles (since June 2023)** and target
  API 34 from 2026-08-31;
  **[VERIFIED]** -- Android "Android App Bundle" note; Google Play "Target API
  level requirements", "Android TV app requirements".

### 2.8 Web

- **Mainstream stack:** a Progressive Web App (TypeScript + a framework,
  service worker, WebAssembly for any heavy crypto core). It is the lightest
  cross-platform surface but the least capable for keys and background work.
- **Secure-context requirement:** many powerful APIs are available only in a
  secure context (HTTPS); service workers can be registered only from secure
  contexts;
  **[VERIFIED]** -- MDN, "Secure contexts", sections "When is a context
  considered secure?" and "Workers" (last modified 2026-09-14),
  https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts .
- **In-browser cryptography exists but is constrained:** the Web Crypto API
  (SubtleCrypto) offers key generation/signing, but it is "Secure context
  required", its algorithms are the standard browser set (AES, ECDSA/ECDH, RSA,
  HKDF, PBKDF2, HMAC -- not post-quantum), and MDN explicitly warns it is "very
  easy to misuse";
  **[VERIFIED]** -- MDN, "Web Crypto API", "Interfaces" and "Browser
  compatibility" (page last modified 2024-09-02),
  https://developer.mozilla.org/en-US/docs/Web/API/Web_Crypto_API .
  A post-quantum client thus bundles its own crypto as WebAssembly rather than
  relying on SubtleCrypto.
- **Not carryable in a browser:** no persistent background process, no arbitrary
  sockets, no real key isolation from page scripts (keys are extracted into JS
  memory). The web surface is a viewer/companion, not a custody surface
  **[ASSUMED]** -- reasoned from the secure-context/service-worker model above,
  not read as an explicit policy clause.

---

## 3. Store policies for crypto wallets and privacy software

### 3.1 Apple App Store Review Guidelines

Source: Apple, "App Review Guidelines" (Last Updated October 16, 2026),
https://developer.apple.com/app-store/review/guidelines/ . All quotes **[VERIFIED]**
on that page.

- **3.1.5 Cryptocurrencies:**
  - **3.1.5(i) Wallets:** "Apps may facilitate virtual currency storage, provided
    they are offered by developers enrolled as an organization." -- a wallet must
    come from an **organization**, i.e. a company account (see 4.1).
  - **3.1.5(ii) Mining:** "Apps may not mine for cryptocurrencies unless the
    processing is performed off device (such as cloud-based mining)."
  - **3.1.5(iii) Exchanges:** allowed "on an approved exchange, provided they are
    offered only in countries or regions where the app has appropriate licensing
    and permissions".
  - **3.1.5(iv) ICOs / crypto-securities:** must come from banks / securities
    firms / approved financial institutions.
  - **3.1.5(v):** "Cryptocurrency apps may not offer currency for completing
    tasks".
- **3.1.1 In-App Purchase:** apps "may not use their own mechanisms to unlock
  content or functionality, such as ... cryptocurrencies and cryptocurrency
  wallets" -- a wallet cannot gate features behind its own coin.
- **2.4.2 Hardware Compatibility / battery:** apps "may not run unrelated
  background processes, such as cryptocurrency mining".
- **5.1.1(ix) Data Collection:** "Apps that provide services in highly regulated
  fields (such as ... crypto exchanges) ... should be submitted by a legal entity
  that provides the services, and not by an individual developer." -- reinforces
  the organization requirement for anything exchange-like.
- **4.2.7 Remote Desktop Clients:** a remote-desktop client "must only connect to
  a user-owned host device ... owned by the user" -- relevant analogy only; not a
  crypto clause.

### 3.2 Google Play (crypto-asset policy)

Sources: Google Play, "Blockchain-based Content" (policy page),
https://support.google.com/googleplay/android-developer/answer/13607354 ; and
"Understanding Google Play's Cryptocurrency Exchanges and Software Wallets
Policy" (changelog dated October 2026),
https://support.google.com/googleplay/android-developer/answer/16329703 . Quotes
**[VERIFIED]** on those pages.

- **Wallets vs exchanges are treated separately.** The Blockchain-based Content
  page says: "The purchase, holding, or exchange of cryptocurrencies should be
  conducted through certified services in regulated jurisdictions", and requires
  compliance with local licensing, but the wallet policy page then carves out a
  **non-custodial software wallet** path explicitly.
- **Declaration is mandatory:** you must "declare that your app is a
  cryptocurrency exchange and/or software wallet in the Financial Features
  Declaration".
- **Country licensing table (exchanges vs wallets):** the policy lists per-country
  licensing for exchanges (e.g. UK FCA, US FinCEN+state money transmitter, Japan
  FSA, EU MiCA CASP authorization, and others), while for **software wallets** the
  table largely returns "Not required" (Hong Kong, Thailand shown as "Not
  required"); the EU row ties CASP authorization to the **exchange** role under
  MiCA (Liechtenstein/Iceland/Norway added "Starting July 2026").
  **[VERIFIED]** -- "Understanding Google Play's Cryptocurrency Exchanges and
  Software Wallets Policy", "About the process" table.
- **The non-custodial escape hatch (the decisive clause):** the "Additional
  Options" in the Financial Features Declaration include, verbatim:
  - "I confirm that my app is a non-custodial software wallet."
  - "I confirm that my app does not offer the purchase, holding, or exchange of
    cryptocurrencies in this country/region and I have applied the necessary
    geo-restriction measures."
  **[VERIFIED]** -- same page, section "Completing the Financial Features
  Declaration form" > "Additional Options".
  So a **non-custodial wallet** (which is what a self-custody private-cash client
  is) can be published without holding the exchange licence, by taking the
  non-custodial declaration and/or geo-restricting.
- **Mining:** "We don't allow apps that mine cryptocurrency on devices. We permit
  apps that remotely manage the mining of cryptocurrency."
  **[VERIFIED]** -- "Blockchain-based Content", "Cryptomining".
- **Tokenized-asset disclosure:** apps that sell or let users earn tokenized
  digital assets must declare it via the Financial features declaration; no
  glamorising of earnings.
  **[VERIFIED]** -- "Blockchain-based Content", "Transparency Requirements for
  Distributing Tokenized Digital Assets".

### 3.3 Microsoft Store (crypto policy)

Source: Microsoft, "Microsoft Store Policies version 7.20" (publish date
September 15, 2026; effective date October 22, 2026),
https://learn.microsoft.com/en-us/windows/apps/publish/store-policies . Quotes
**[VERIFIED]** on that page.

- **10.2.6 (Security -- crypto):** "Apps that enable the mining of cryptocurrency
  on-device are not allowed. Cryptocurrency products that only view public keys
  (wallet addresses) and associated transaction records are allowed. Apps that
  enable remote management of the mining of cryptocurrency, cryptocurrency
  wallets, and trading platforms are allowed, but must be distributed by a
  Company account."
- **10.8.3 (Financial Transactions -- company account):** "If your product
  requires financial account information, you must submit that product from a
  company account type. Products from individual accounts cannot require
  financial information for primary functionality. Financial information
  includes ... initiating cryptocurrency transactions, access to cryptocurrency
  exchanges, API secret keys, **private keys, or recovery phrases**."
  -- This is the clause that forces a real wallet (one that holds keys or signs
  transactions) into a **Company account**; only a view-only explorer-style app
  is allowed for an individual.
- **10.14 Account Type:** company accounts are required for businesses and for
  "any person acting in relation to their trade or profession"; individual
  accounts remain "appropriate for a single developer working on their own".
- **11.8 Illegal Activity (content):** the product "must not contain content or
  functionality that encourages, facilitates or glamorizes illegal activity in
  the real world" -- the generic clause a regulator-facing complaint could hang
  on.
- **10.8.1 / 10.8.2 (payments):** Microsoft's own in-product purchase API is
  mandatory for games and Xbox; non-game PC products may use a secure third-party
  purchase API. A wallet's receive/send is not an "in-product purchase", so it is
  not forced through Microsoft billing.

### 3.4 What the stores say about privacy coins / anonymising features

- **No store in scope names "privacy coins", "Monero", or "anonymising features"
  as a banned category.** Apple (3.1.5), Google Play (Blockchain-based Content /
  the wallet policy) and Microsoft (10.2.6) regulate wallets, mining and
  exchanges, and none of the pages read here contains an explicit privacy-coin
  prohibition. **[VERIFIED by absence]** -- read on the pages cited above; the
  absence of a clause is a fact about these documents, not permission.
- **The risk instead comes from generic clauses:** Microsoft 11.8 ("facilitates or
  glamorizes illegal activity"), Apple 5.4 / the general Illegal-activity framing
  in "5. Legal" ("apps that solicit, promote, or encourage criminal or clearly
  reckless behavior will be rejected"), and Apple 1.1.6 false-information rules.
  A privacy feature is not named, but a reviewer can map it to these general
  clauses. **[VERIFIED]** -- Apple "5. Legal" intro and 1.1.6; Microsoft 11.8.
- **Practical read:** the stores permit a self-custody wallet with privacy
  features today (see the precedents in section 5), but they reserve a broad,
  discretionary "illegal activity" clause, so privacy branding invites review
  friction rather than a named ban.

### 3.5 Which stores allow a wallet that talks to a user-run node

| Store | Self-custody wallet allowed? | Wallet talking to a user-run node? | Source (section) |
|-------|------------------------------|------------------------------------|------------------|
| Apple App Store | Yes, **only from an organization-enrolled developer** | Not addressed specifically; a self-hosted node over plain HTTP hits ATS (needs TLS or a justified exception) | Guidelines 3.1.5(i); ATS "Overview" |
| Google Play | Yes -- explicit **non-custodial software wallet** declaration path, no exchange licence needed | Not restricted; the policy regulates custody and exchange activity, not the wallet's peer | Crypto wallet policy, "Additional Options" |
| Microsoft Store | Only a **view-only** wallet for individuals; a real wallet (holds keys / signs) needs a **Company account** | Not restricted by a named clause, but the Company-account rule applies | Policies 10.2.6 and 10.8.3 |
| Flathub (Linux) | Yes, no crypto-specific rule | Not restricted; sandbox and source-build rules apply instead | Flathub "Requirements" |

None of the three mobile/desktop stores **forbids** a wallet from connecting to a
node the user operates; the gate is account type (Apple, Microsoft) and, on iOS,
the ATS requirement that the connection be TLS. **[VERIFIED]** -- as cited above.

---

## 4. Publishing mechanics that are easy to underestimate

### 4.1 Accounts and fees

- **Apple Developer Program: 99 USD per membership year.**
  **[VERIFIED]** -- Apple, "Become a member", "Terms and payment",
  https://developer.apple.com/programs/enroll/ (undated, accessed 2026-12-13).
  - **Individual enrollment** requires an Apple Account with two-factor auth and
    your legal name; the seller name is the person.
  - **Organization enrollment** requires "legal binding authority", a "legal
    entity name and status" (DBAs, fictitious names, trade names and branches are
    not accepted), a **D-U-N-S Number** assigned by Dun & Bradstreet, a work email
    on the org domain, and a public, functional org website.
  `[VERIFIED]` -- same page, sections "Enrolling as an individual" and "Enrolling
  your organization".
  - Because 3.1.5(i) requires a wallet to be "offered by developers enrolled as an
    organization", an individual Apple account **cannot** publish the wallet; the
    organization path (D-U-N-S and a legal entity) is mandatory. `[VERIFIED]` --
    Guidelines 3.1.5(i) + enrollment page.
- **Google Play: a one-time registration fee applies** (commonly 25 USD).
  `[ASSUMED]` -- not re-read on a Google page in this pass; confirm on the Play
  Console sign-up page before budgeting.
- **Microsoft Partner Center: an account is required; individual vs company
  account types exist.** A wallet needs a **company** account (policy 10.8.3 /
  10.14). `[VERIFIED]` for the account-type rule; the registration fee itself was
  not read here (`[ASSUMED]`).

### 4.2 Review timelines

- **Apple:** review is thorough and not fixed; complex or novel apps "may require
  greater scrutiny", and repeated rejections lengthen it. `[VERIFIED]` -- App
  Review Guidelines, "After You Submit" > "Timing".
- **Google Play production access:** after the closed test, Google "reviews your
  submission ... usually takes seven days or less, but can occasionally take
  longer". `[VERIFIED]` -- "App testing requirements for new personal developer
  accounts", "Application review outcomes",
  https://support.google.com/googleplay/android-developer/answer/14151465 .
- **Microsoft:** certification/appeal handling averaged "2.37 days" for the
  2025-07-01..2026-06-30 window (published statistic). `[VERIFIED]` -- Microsoft
  Store Policies, "Certification Appeal Process" statistics table.
- Expect **weeks, not days, end to end** for a new crypto wallet. `[ASSUMED]` --
  inferred from the three above.

### 4.3 The health / account requirements newcomers miss

- **Apple individual vs company** (see 4.1). For a wallet this is not optional:
  organization enrollment is required.
- **Google Play's rule for new personal accounts is 12 testers, not 20.** "You
  must run a closed test ... At least 12 testers must be opted in to your closed
  test continuously for the preceding 14 days" before you can apply for production
  access. `[VERIFIED]` -- "App testing requirements for new personal developer
  accounts", sections "Overview of testing requirements" and "Testing tracks and
  requirements". (The owner's brief mentions a "20-tester rule"; the current
  published figure is **12 testers / 14 days** for personal accounts created after
  2023-11-13. Correct the assumption.)
- **EU DSA trader declaration -- both stores now require it:**
  - **Apple:** "Articles 30 and 31 of the Digital Services Act (DSA) require Apple
    to verify and display trader contact information for all traders distributing
    apps on the App Store in the European Union (EU). This includes an address,
    phone number, and email address." `[VERIFIED]` (via the page title/text
    returned for) Apple, "Manage European Union Digital Services Act trader
    requirements",
    https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-european-union-digital-services-act-trader-requirements/ .
    The original deadline to submit updates was 2024-10-16, and apps without a
    verified trader status were to be removed from the EU storefront by
    2025-02-17. `[ASSUMED]` -- deadline dates from secondary reporting, not read
    on Apple's page.
  - **Google Play:** "all active developer accounts must declare whether they are
    a trader or non-trader under European Economic Area (EEA) and United Kingdom
    (UK) laws in Play Console. This declaration must be completed by February 1,
    2027." `[VERIFIED]` -- Google Play, "Trader status declaration",
    https://support.google.com/googleplay/android-developer/answer/17594752
    (figure confirmed via the page's own summary text).

### 4.4 What an individual developer in the EU must declare

- A **DSA trader/non-trader status** to each store (Apple and Google Play), which
  for a paid or commercial app means publishing **name, address, phone and email**
  on the product page. `[VERIFIED]` -- as cited in 4.3.
- **Apple, additionally:** the **encryption export declaration**
  (`ITSAppUsesNonExemptEncryption`), which for a crypto client is mandatory and
  may require an export-compliance code. `[VERIFIED]` -- "Complying with
  Encryption Export Regulations".
- A **privacy policy** (all three stores) and, on Google Play, the Data safety
  form. `[VERIFIED]` for the privacy-policy requirement for Microsoft (10.5.1)
  and Apple (5.1.1(i)); the Google Data safety form is standard but was not read
  in this pass. `[ASSUMED]` for the Google-specific form.
- Note: the store's trader rules sit ON TOP of any national financial-authority
  obligation. A non-custodial wallet generally avoids the exchange licence, but
  the trader/consumer-law disclosures still apply. `[VERIFIED for the store
  rules; ASSUMED for the national-law interaction]`.

---

## 5. Precedents: privacy-coin wallets already on these stores

### 5.1 Published today (App Store, read live)

- **Cake Wallet** -- seller "Cake Technologies, LLC", category Finance, age 4+,
  described as "open source & non-custodial", with "Native Tor integration" and
  "Best-in-class Monero support"; the same developer also publishes
  **"Monero.com by Cake Wallet Non-Custodial Monero Wallet"** and **"Cupcake by
  Cake Wallet Non-Custodial Offline Wallet"**.
  `[VERIFIED]` -- Apple, App Store listing,
  https://apps.apple.com/us/app/cake-wallet/id1334702542 (accessed 2026-12-13).
  This is the single most important precedent: a **Monero-only, Tor-capable,
  non-custodial wallet, from an LLC (organization account), is live on the App
  Store today.** It answers "can it be published at all" with a concrete yes, for
  a privacy coin.
- Other private/self-custody wallets visible on the same storefront include
  **BlueWallet** (Bitcoin/Lightning), **Zodl: Zcash Wallet** ("Send truly private
  payments"), **Edge**, **Atomic Wallet** and **ChangeNOW**.
  `[VERIFIED]` -- "You Might Also Like" links on the Cake Wallet page above.
- **Wallets removed because they held keys cannot be observed; removal is the
  exception, and today's live presence of the above shows privacy wallets are
  accepted.** `[ASSUMED]` -- general statement.

### 5.2 Historical removals (secondary sources)

- **Apple removed Bitcoin wallet apps in 2013-2014.** Coinbase's app was removed
  less than a month after launch (November 2013), and Blockchain.info's wallet was
  pulled in February 2014; press coverage at the time attributed it to Apple's
  then-opaque policy on Bitcoin apps, after which Apple relaxed to permit wallets
  (the modern 3.1.5 clause followed). `[ASSUMED]` -- secondary reporting:
  CoinDesk (2013-11-15), TechCrunch (2013-11-15), AppleInsider (2014-02-06), Wired
  (2014-02), TIME, MacRumors (2013-12-09), Business Insider (2013-12). Not read on
  an Apple page.
  **Lesson:** Apple's crypto stance has historically been opaque and reversible;
  the current 3.1.5 text is the guardrail, not a promise.
- **Samourai Wallet (privacy/CoinJoin Bitcoin wallet) -- legal, not store, failure.**
  In April 2024 the U.S. DOJ charged its founders with money laundering and
  operating an unlicensed money-transmitting business over its mixing feature; the
  founders pleaded guilty in July 2025, and in November 2025 were sentenced (5 and
  4 years respectively, with fines), with roughly USD 6.4m of Bitcoin seized.
  `[ASSUMED]` -- Wikipedia summary of a defined list of court/press sources (WSJ,
  Forbes, Law360, Bloomberg Law, DL News, Yahoo), page last edited 2026-11-25,
  https://en.wikipedia.org/wiki/Samourai_Wallet .
  **Lesson:** the binding risk to a privacy-cash client is regulatory/legal
  (money-transmitter classification of a mixing/privacy feature), not the store
  clause -- and this risk is jurisdiction-specific.

### 5.3 What the precedents show

- A **non-custodial Monero wallet is shippable on the App Store today** (Cake /
  Monero.com), from an organization account. `[VERIFIED]`.
- The **first-order gate is account structure (organization / company), not the
  existence of privacy features.** `[VERIFIED]` -- Apple 3.1.5(i), Microsoft
  10.8.3.
- The **second-order gate is jurisdiction**: privacy/mixing features invite a
  money-transmitter analysis in some countries (Samourai). `[ASSUMED]`.

---

## 6. The hardest platform to ship on (judgement)

**iOS (and by extension the whole Apple App Store fleet: iOS, Watch, macOS App
Store).** Reasons, each tied to a clause read above:

1. A wallet may be published **only by an organization** (Guidelines 3.1.5(i)),
   which forces the full company enrollment path: legal entity + **D-U-N-S** + org
   domain + org website (enrollment page). An individual developer cannot ship it.
2. Every crypto client triggers the **U.S. encryption-export declaration**
   (Complying with Encryption Export Regulations), an extra compliance step.
3. Networking to a user's own node collides with **ATS**, which blocks cleartext
   and requires TLS 1.2+ with modern ciphers unless an exception is declared and
   justified to review.
4. Background execution is opportunistic and minutes-long, so no node/sync daemon
   (Background Tasks).
5. Review is subjective and historically opaque on crypto (the 2013-2014 reversals
   `[ASSUMED]`), and 5.1.1(ix) pushes anything exchange-adjacent toward a legal
   entity.

Windows is the second-hardest: a real wallet there also needs a **Company
account** (Microsoft 10.8.3 / 10.14), but Windows needs no notarisation and its
certification path (Microsoft) is comparatively mechanical. Google Play is the
most permissive of the three because it names an explicit **non-custodial software
wallet** declaration path.

---

## 7. Sources (accessed 2026-12-13 unless noted)

Apple
1. App Review Guidelines (Last Updated October 16, 2026) --
   https://developer.apple.com/app-store/review/guidelines/ (sections 3.1.5,
   3.1.1, 2.4.2, 5.1.1(ix), 4.2.7, "5. Legal", "After You Submit").
2. Complying with Encryption Export Regulations --
   https://developer.apple.com/documentation/security/complying-with-encryption-export-regulations
3. Become a member (enrollment; 99 USD/yr; D-U-N-S) --
   https://developer.apple.com/programs/enroll/
4. Notarizing macOS software before distribution --
   https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution
5. App Sandbox (network/USB/Bluetooth entitlements) --
   https://developer.apple.com/documentation/security/app-sandbox
6. Preventing Insecure Network Connections (ATS) --
   https://developer.apple.com/documentation/security/preventing-insecure-network-connections
7. Background Tasks (BGTaskScheduler / BGProcessingTask) --
   https://developer.apple.com/documentation/backgroundtasks
8. Manage EU DSA trader requirements --
   https://developer.apple.com/help/app-store-connect/manage-compliance-information/manage-european-union-digital-services-act-trader-requirements/
9. App Store listing: Cake Wallet --
   https://apps.apple.com/us/app/cake-wallet/id1334702542

Google Play / Android
10. Financial Services (policy) --
    https://support.google.com/googleplay/android-developer/answer/9876821
11. Blockchain-based Content (crypto policy) --
    https://support.google.com/googleplay/android-developer/answer/13607354
12. Understanding Google Play's Cryptocurrency Exchanges and Software Wallets
    Policy (changelog October 2026) --
    https://support.google.com/googleplay/android-developer/answer/16329703
13. App testing requirements for new personal developer accounts (12 testers /
    14 days) --
    https://support.google.com/googleplay/android-developer/answer/14151465
14. Device and Network Abuse --
    https://support.google.com/googleplay/android-developer/answer/9888379
15. Target API level requirements for Google Play apps --
    https://support.google.com/googleplay/android-developer/answer/11926878
16. Trader status declaration (deadline February 1, 2027) --
    https://support.google.com/googleplay/android-developer/answer/17594752
17. Background execution limits (Android 8.0) --
    https://developer.android.com/about/versions/oreo/background
18. Restrictions on starting foreground services --
    https://developer.android.com/develop/background-work/services/fgs/restrictions-bg-start
19. Create apps for Wear OS (standalone) --
    https://developer.android.com/training/wearables/apps/standalone-apps
20. Get started with TV apps --
    https://developer.android.com/training/tv/start/start
21. Android App Bundle --
    https://developer.android.com/guide/app-bundle

Microsoft
22. Microsoft Store Policies version 7.20 (publish 2026-09-15; effective
    2026-10-22) --
    https://learn.microsoft.com/en-us/windows/apps/publish/store-policies
    (sections 10.2.6, 10.8.1-3, 10.14, 11.8, "Certification Appeal Process").
23. What is MSIX? (updated 2026-12-08) --
    https://learn.microsoft.com/en-us/windows/msix/overview
24. Packaging overview (updated 2026-08-29) --
    https://learn.microsoft.com/en-us/windows/apps/package-and-deploy/packaging/

Web / Linux
25. MDN, Secure contexts (last modified 2026-09-14) --
    https://developer.mozilla.org/en-US/docs/Web/Security/Defenses/Secure_Contexts
26. MDN, Web Crypto API (last modified 2024-09-02) --
    https://developer.mozilla.org/en-US/docs/Web/API/Web_Crypto_API
27. Flathub, Requirements --
    https://docs.flathub.org/docs/for-app-authors/requirements

Secondary (precedent only)
28. Samourai Wallet -- https://en.wikipedia.org/wiki/Samourai_Wallet
    (page last edited 2026-11-25; summarises WSJ / Forbes / Law360 / Bloomberg
    Law / DL News / Yahoo).
29. 2013-2014 Apple Bitcoin-wallet removals -- CoinDesk (2013-11-15), TechCrunch
    (2013-11-15), AppleInsider (2014-02-06), Wired (2014-02), TIME, MacRumors
    (2013-12-09), Business Insider (2013-12).

---

## 8. Open items to confirm before any go/no-go

- The Google Play one-time registration fee and the Microsoft account fee were not
  read on the vendors' own pages in this pass (`[ASSUMED]`). Confirm current
  amounts.
- The exact Apple DSA deadline dates in 4.3 come from secondary reporting; read
  Apple's own page for the authoritative dates.
- Whether Apple today explicitly tolerates a self-hosted-node connection (as
  opposed to merely not banning it) was not found stated; the operative rule is
  ATS, not a wallet clause. Confirm against a live submission if it matters.
- No store in scope publishes a named "privacy coin" ban; treat the generic
  "illegal activity" clauses (Apple "5. Legal", Microsoft 11.8) as the live risk
  surface and re-check them at submission time.
