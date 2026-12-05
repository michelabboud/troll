# Image assets

Every image here records how it was made, so it can be regenerated or replaced.

## `troll-hero.png`

- **Used by:** the top of `README.md`.
- **Made:** 2026-11-29, AI-generated with model `gpt-6-luna`, one of four variants; chosen by the maintainer.
- **Processing:** resized from 1774×887 to 1200×600, metadata stripped, reduced to a
  256-colour palette (ImageMagick `convert -resize 1200x -strip -colors 256`), 444 KB.
- **SHA-256:** `ebbb1a539fd10f08d60d0588eedc06b9e2cb6859debb8466689967460f776489`
- **Licence:** distributed with this repository under its MIT licence.
- **Prompt:**

  > Storybook illustration, wide banner composition (about 2:1). A cute, friendly,
  > round-bellied troll with mossy green skin, a big nose, a warm grin and a knitted
  > scarf stands guard on an old arched stone bridge, leaning on a huge wooden club.
  > Behind him, across the river, a small cosy castle with banners. On the bridge stands
  > a little wooden toll booth with a hand-painted sign that reads "PORTS". The bridge
  > gate has numbered plaques: 8080, 5432, 3000. A short queue of tiny carts and little
  > sailing boats waits politely to cross, each carrying a small numbered flag. Warm
  > golden-hour colours, soft painterly texture, clean shapes, gentle outlines, high
  > contrast so it reads well at small size and on both light and dark backgrounds.
  > Whimsical and kind, not scary. No other text besides "PORTS" and the three numbers.

## The storybook set: `readme/*.webp`

- **Used by:** `README.md`. The earlier plain README, kept at
  `docs/archive/2026-11-29-README-plain.md`, still uses `troll-hero.png`.
- **Made:** 2026-11-29, AI-generated with model `gpt-6-luna`, one image per prompt; the maintainer asked for a cute, funny,
  anime-flavoured mascot.
- **Processing:** WebP, quality 82, method 6, metadata stripped (`cwebp -q 82 -m 6
  -resize W 0 -metadata none`); the hero at 1200 px wide, the others at 520 px.
- **Licence:** distributed with this repository under its MIT licence.
- **Prompts:** each prompt below is shown with the shared character and style text
  that every prompt included.

Shared character text:

> The same character in every picture: a tiny chibi bridge troll mascot named Troll, mint-green skin, huge sparkly anime eyes with star highlights, rosy blush cheeks, two small white tusks in a happy grin, pointy ears, a messy dark-green hair tuft with a leaf in it, a cozy red knitted scarf, a little brown tunic with a belt, and an oversized wooden club that is comically bigger than him.

Shared style text:

> Style: cute kawaii anime chibi illustration, clean bold line art, soft cel shading, pastel palette of mint, peach, sky blue and warm gold, sparkle and motion effects, playful and funny, high contrast and readable at small size. Original character, not based on any existing franchise. No text except the words and numbers given.

### `readme/hero.webp`

SHA-256 `c1ddfeeaf731f0b4ead3641b07c4d1a4ec3380f5914f3d84e31b55ea7f4ad468`

> Wide banner composition, about 2:1. [character] He stands proudly on a little arched stone bridge in front of a toll booth with a hand-painted sign that says "PORTS", holding up one paw like a crossing guard while hugging his giant club, puffing out his chest with a determined but adorable face and a small speech bubble that says "Ticket, please!". A queue of tiny cute critters (a bunny, a fox, a sleepy cat, a little robot) waits politely in toy carts, each holding a small flag numbered 8080, 5432, 3000 and :0. Behind the river, a tiny pastel castle with banners and a big round sun. [style]

### `readme/permanent.webp`

SHA-256 `c5419f1730d2efa9128e4ba84091096d1e0f14b15e76873fa770d37c1a2c6500`

> Square composition. [character] He proudly plants a little flag numbered 8123 on top of a tiny cozy castle tower, as if claiming it forever, with a big satisfied grin, sparkles around the flag and a small banner below reading "PERMANENT". Light pastel sky background with soft clouds. [style]

### `readme/lease.webp`

SHA-256 `baeb147ee76e563136f868a53b2094fbfb2d6f8cca0a350b117099a9f9fb1991`

> Square composition. [character] He hands a big golden paper ticket to a small happy fox with both paws, bowing slightly like a polite ticket clerk. The ticket says "LEASE 20017" and has a little clock drawn on it with "24h". A tiny hourglass floats beside them with sparkles. Light pastel background. [style]

### `readme/ephemeral.webp`

SHA-256 `da4bf3b2b4c54b6427a791a3dea9c13b784151ab18dc363fc4cf25f440630f31`

> Square composition. [character] He cheerfully waves a tiny smiling robot in a toy cart straight past the toll booth without stopping it, with speed lines behind the cart. The cart has a flag that says ":0" and the troll has a speech bubble that says "Port zero? Go right ahead!". Light pastel background. [style]

### `readme/oath.webp`

SHA-256 `b6898a7d449d886bfb95eaa50384f726e96c2870fb245a19ad50fcdcc8dd462f`

> Square composition. [character] He sits cross-legged hugging a big thick ledger book with a small padlock on it and the words "registry.toml" on the cover, his giant club resting on the ground beside him with a little flower growing on it, eyes closed with a peaceful happy smile, little hearts floating around, as if solemnly promising to protect it and never swing the club. Light pastel background. [style]

## The console screenshots: `console/console-light.png` and `console/console-dark.png`

- **Used by:** `README.md` (light) and `docs/guides/console.md` (both).
- **Shows:** `console-light.png` is the Daylight theme on the **Console** screen in the
  **Cards** layout. `console-dark.png` is the Slate theme on the **Apps and local ports**
  screen (`/?screen=apps`) in the **List** layout.
- **Made:** 2026-12-06, by Playwright's headless Chromium against the page that `troll serve`
  embeds at 0.0.86, from the redesigned console files at commit `b03c20c`.
  Both images are 1280 px wide: viewport 1280×900, device scale 1, time zone UTC, locale
  `en-US`, the page clock fixed at 2026-01-01 12:00 UTC so lease times are the same on every
  run. The light image is a full-page capture clipped to its top 1935 px, which ends after the
  **Leases** section (1280×1935). The dark image is the whole page (1280×1845). Neither was
  processed after capture.
- **Data:** synthetic and held by the holder `demo`; no registry or listener of the
  machine that took the pictures appears. The images were taken from a throwaway `troll serve
  --port 0` (the browser tests' `running_troll` fixture, with its own temporary home and
  registry). The page's four reads (`/api/v1/ports`, `/drift`, `/apps`, `/zones`) were answered
  by Playwright routes with made-up JSON, every write was aborted, and the theme and layout were
  set by writing the two display-preference keys before the page loaded. The made-up registry:

  | Kind | Entries |
  |---|---|
  | App `storefront` | `web` 13000 (HTTP, `/`), `api` 13001, `postgres` 13002 (service), `redis` 13003 (service, silent) |
  | Single claims | `metrics` 47100 (service, used by `storefront`, `/`), `docs-site` 47110 (`/guide`), `mail-catcher` 47120 on `::1` (service, silent, `/`) |
  | Leases | `ci-runner` 20017, 4 minutes left, `ci-runner` 20020, 1 hour left, and the stack `review-7` for `storefront`: 20018 `web` and 20019 `api`, 90 minutes left |
  | Listening with no claim | 5173 `dev-server` and 8088 `static-server`, both third-party |
  | Red zone | `vendor-range`: 47110 and 47500-47599, reason "Reserved for the vendor VPN" |

  The process names and process IDs are invented. The `/drift` answer was built from these
  rows as `crates/troll-core/src/drift.rs` builds it: **Claimed silent** lists the four
  entries with no listener (`redis` 13003, `mail-catcher` 47120 and the leases 20019 and
  20020), **Leases expiring within 2 h** the four leases, **Listening unclaimed** the two
  sockets and **Zone conflicts** the claim on 47110; each count is the length of its list.
- **SHA-256:** light `86e7cd82584018ea46fd5749dff1737ac0ef261145824044724d971d263fbb0f`,
  dark `c5c14e0aadb55b0c0ab6a598f79da7e41ec2e4b9f230d47f25fafcf55e209759`.
- **Licence:** distributed with this repository under its MIT licence.
