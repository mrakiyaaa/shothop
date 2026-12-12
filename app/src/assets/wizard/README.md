# Setup wizard pictures

The setup wizard shows a picture next to each phone step. The files here are
**placeholders** (a grey phone outline that says "Photo needed"). Replace each
one with a real phone screenshot, keeping the file name. The wizard picks the
files up through `src/lib/phoneGuides.ts`; no code change is needed when the
format stays SVG. For PNG or WebP files, change the extension in the imports
there.

Guidelines for the real pictures:

- A screenshot taken on the phone itself (portrait), cropped to the part of
  the screen that matters, about 360 x 600 px. Shown at 60 x 100 px (120 x 200 on 200% screens).
- English system language, light theme, no personal data (no names, phone
  numbers, accounts, Wi-Fi names, IP addresses or notifications).
- Highlight the item to tap if it's hard to spot (a simple rounded outline).
- Keep each file under 60 KB (`pngquant` or `cwebp` help).

| File                             | Phone                                        | What to capture                                                                                                         |
| -------------------------------- | -------------------------------------------- | ----------------------------------------------------------------------------------------------------------------------- |
| `samsung-build-number.svg`       | Samsung (One UI 5 or later)                  | Settings > About phone > Software information, with **Build number** visible                                            |
| `samsung-usb-debugging.svg`      | Samsung                                      | Settings > Developer options, with **USB debugging** turned on                                                          |
| `samsung-wireless-debugging.svg` | Samsung (Android 11+)                        | Settings > Developer options, with **Wireless debugging** visible                                                       |
| `huawei-build-number.svg`        | Huawei (EMUI 10-12 or HarmonyOS 2-4)         | Settings > About phone, with **Build number** (or **Software version**) visible                                         |
| `huawei-usb-debugging.svg`       | Huawei                                       | Settings > System & updates > Developer options, with **USB debugging** and **Allow ADB debugging in charge only mode** |
| `huawei-usb-mode.svg`            | Huawei                                       | The **Use USB to** prompt after plugging in, with **Transfer files** selected                                           |
| `huawei-wireless-debugging.svg`  | Huawei (HarmonyOS 3-4, if it has the option) | Developer options with **Wireless debugging** visible                                                                   |
| `other-build-number.svg`         | Pixel or another Android 11+ phone           | Settings > About phone, with **Build number** visible                                                                   |
| `other-usb-debugging.svg`        | Pixel or another Android phone               | Settings > System > Developer options, with **USB debugging** turned on                                                 |
| `other-wireless-debugging.svg`   | Pixel or another Android 11+ phone           | Developer options > **Wireless debugging** screen with **Pair device with QR code**                                     |
| `allow-usb-debugging.svg`        | Any                                          | The **Allow USB debugging?** prompt with **Always allow from this computer** ticked                                     |
| `take-screenshot.svg`            | Any                                          | A photo or drawing of the phone's side buttons: Power + Volume down pressed together                                    |

"Capture wizard photos" is listed under "Needs a human check" in
`docs/PROGRESS.md` until these are replaced.
