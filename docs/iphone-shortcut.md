# The "Send to ShotHop" shortcut

This is the recipe for the Apple Shortcut that sends iPhone screenshots to ShotHop over the local Wi-Fi. You build it **once** on an iPhone, then share it as an iCloud link. Everyone else installs it from that link (QR 1 in ShotHop's iPhone setup) and pairs it with their PC by scanning QR 2.

What the shortcut does:

1. Takes the image from the Share sheet, or takes a screenshot itself when it runs from Back Tap.
2. Reads its saved pairing from Files (`Shortcuts/ShotHop/config.json`). The first time, it scans QR 2, checks it's ShotHop pairing data and saves it.
3. Converts the image to PNG and sends it to ShotHop with the pairing token.
4. Shows "Sent to ShotHop", or what went wrong. If ShotHop says `pair_again`, it deletes the saved pairing so the next run scans QR 2 again.

The shortcut itself holds **no secrets**: the token is only in the `config.json` on each iPhone. That's what makes it safe to share the shortcut's link.

Written for iOS 17 and 18. Action names are shown in **bold**; type them into the search box at the bottom of the Shortcuts editor to find them.

## Build it

### A. Create the shortcut

1. Open **Shortcuts**, tap **+**, and name the shortcut **Send to ShotHop** (tap the name at the top > **Rename**). The name matters: ShotHop's instructions and Back Tap refer to it.
2. Tap the **(i)** (shortcut details) button at the bottom and turn on **Show in Share Sheet**. Close the details.
3. At the top, the first action now reads **Receive Any input from Share Sheet**. Tap **Any**, deselect everything, and select only **Images**. Tap **If there's no input** and choose **Continue**.

### B. The image (from the Share sheet, or a new screenshot)

4. Add **If**. Set it to: **Shortcut Input** **does not have any value**.
5. Inside the If, add **Take Screenshot**. (Optional, see "Known issues": add **Wait** 1 second before it.)
6. After it, add **Set Variable**: name **Photo**, input **Screenshot**.
7. In the **Otherwise** part, add **Set Variable**: name **Photo**, input **Shortcut Input**.
8. (**End If** closes the block.)

### C. The pairing (read it, or scan QR 2 the first time)

9. Add **Get File from Folder**. Folder: **Shortcuts**. File path: `ShotHop/config.json`. Turn **off** **Error If Not Found**.
10. Add **If**: **File** **does not have any value**.
11. Inside the If, add **Scan QR/Barcode**.
12. Add **Get Dictionary from Input**, input **QR/Barcode**.
13. Add **Get Dictionary Value**: get **Value** for key `v` in **Dictionary**.
14. Add **If**: **Dictionary Value** **is not** `1`.
15. Inside that If, add **Show Alert**: title `Not a ShotHop code`, message `Scan the pairing code (QR 2) in ShotHop's iPhone setup.` Turn off **Show Cancel Button**.
16. Add **Stop This Shortcut**. (The inner **End If** follows.)
17. After the inner End If, add **Text** and put the **QR/Barcode** variable in it (tap the text field, then pick **QR/Barcode** from the variable bar).
18. Add **Set Name**: set the name of **Text** to `config.json`.
19. Add **Save File**: save **Renamed Item** to **Shortcuts**. Turn **off** **Ask Where to Save**. Subpath: `ShotHop/config.json`. Turn **on** **Overwrite If File Exists**.
20. Add **Set Variable**: name **Config**, input **Dictionary** (from step 12).
21. In the **Otherwise** part of the outer If, add **Get Dictionary from Input**, input **File**.
22. Add **Set Variable**: name **Config**, input **Dictionary** (the one from step 21).
23. (**End If** closes the block.)

### D. Pick the address

ShotHop's pairing data holds the PC's name (`h`, like `desktop-1.local`), its addresses on the network (`ip`) and the port (`p`). Shortcuts can't catch a failed connection (there's no "try" action, so **Get Contents of URL** stops the shortcut if an address can't be reached). So the shortcut picks one address before it sends: a saved address on the iPhone's current network if there is one, otherwise the PC's name.

24. Add **Get Current IP Address**: **Local**, **IPv4**.
25. Add **Split Text**: split **Current IP Address** by **Custom** `.`.
26. Add **Get Items from List**: get **Items in Range** from index `1` to `3` of **Split Text**.
27. Add **Combine Text**: combine **Items in Range** with **Custom** `.`.
28. Add **Text**: put **Combined Text** in it, followed by a dot. (It reads, for example, `192.168.1.`.) Then add **Set Variable**: name **Network**, input **Text**.
29. Add **Get Dictionary Value**: get **Value** for key `ip` in **Config**.
30. Add **Repeat with Each** item in **Dictionary Value**.
31. Inside the repeat, add **If**: **Repeat Item** **begins with** **Network**.
32. Inside that If, add **Set Variable**: name **Host**, input **Repeat Item**. (**End If**, then **End Repeat**.)
33. After the repeat, add **If**: **Host** **does not have any value**.
34. Inside it, add **Get Dictionary Value**: get **Value** for key `h` in **Config**, then **Set Variable**: name **Host**, input **Dictionary Value**. (**End If**.)

### E. Send it

35. Add **Convert Image**: convert **Photo** to **PNG**. Turn **off** **Preserve Metadata** (show more options).
36. Add **Get Dictionary Value**: key `p` in **Config**. Then **Set Variable**: name **Port**, input **Dictionary Value**.
37. Add **Get Dictionary Value**: key `t` in **Config**. Then **Set Variable**: name **Token**, input **Dictionary Value**.
38. Add **Get Device Details**: **Device Name**.
39. Add **Text**: `http://` then the **Host** variable, `:`, the **Port** variable, then `/v1/screenshots`. It reads `http://Host:Port/v1/screenshots`.
40. Add **Get Contents of URL** with the URL **Text**. Tap **Show More**:
    - Method: **POST**.
    - Headers: add three:
      - `Authorization` = `Bearer ` (with a space) then the **Token** variable
      - `Content-Type` = `image/png`
      - `X-ShotHop-Device` = **Device Name**
    - Request Body: **File**, and pick **Converted Image**.

### F. Say how it went

41. Add **Get Dictionary Value**: key `error` in **Contents of URL**. Then **Set Variable**: name **Problem**, input **Dictionary Value**.
42. Add **If**: **Problem** **is** `pair_again`.
43. Inside it, add **Delete Files**, input **File** from step 9 (the saved pairing). Turn **off** **Confirm Before Deleting**. If **File** has no value here (the pairing was scanned in this run), use **Get File from Folder** again first, exactly as in step 9, and delete its result.
44. Add **Show Notification**: `ShotHop asks to pair again. Run Send to ShotHop again and scan the pairing code in ShotHop.`
45. Add **Stop This Shortcut**. (**End If**.)
46. Add **If**: **Problem** **has any value**.
47. Inside it, add **Get Dictionary Value**: key `message` in **Contents of URL**, then **Show Notification**: `ShotHop: ` followed by **Dictionary Value**. Add **Stop This Shortcut**.
48. In its **Otherwise** part, add **Show Notification**: `Sent to ShotHop`. Turn **off** **Play Sound** (show more). (**End If**.)

Tap **Done**.

### G. Try it on your iPhone

1. In ShotHop on the PC: **Settings > Receive from iPhone** on, then open **iPhone setup** (the "iPhone setup" link on the status card). QR 2 is on screen.
2. On the iPhone, run **Send to ShotHop** from the Shortcuts app. Allow **Shortcuts to find devices on your local network** when asked (one time). It takes a screenshot, asks to scan: point it at QR 2.
3. The PC shows "Screenshot copied"; press Ctrl+V in Excel. The iPhone shows "Sent to ShotHop".
4. Back Tap: **Settings > Accessibility > Touch > Back Tap > Double Tap > Send to ShotHop**. Double-tap the back of the iPhone.
5. From Photos: open a screenshot, tap **Share**, choose **Send to ShotHop**.

If Windows Firewall asks about ShotHop, choose **Private networks** and **Allow**.

## Share it as an iCloud link

1. In the Shortcuts app, long-press **Send to ShotHop** > **Share** > **Copy iCloud Link**. (If it asks, the shortcut shares without your files: `config.json` and its token stay on your iPhone.)
2. On the PC, paste the link into `app/src/config/iphone.ts`:

   ```ts
   export const iphoneShortcutUrl = "https://www.icloud.com/shortcuts/0123456789abcdef0123456789abcdef";
   ```

3. Run the tests (`pnpm test`) and build. ShotHop's iPhone setup now shows the link as QR 1 instead of "Shortcut link not set yet".
4. If you change the shortcut later, share it again: a new iCloud link is made each time. Update `iphoneShortcutUrl` and release.

## What ShotHop expects (for checking the shortcut)

- `POST http://<host>:<port>/v1/screenshots` with `Authorization: Bearer <t>` and the PNG as the body (`Content-Type: image/png`). A `multipart/form-data` body with one image also works (Request Body **Form**, one **File** field).
- Answers are JSON: `{ "ok": true, "ms": 350 }`, or `{ "ok": false, "error": "...", "message": "..." }`. `error` is one of `pair_again` (401), `too_many_requests` (429, more than 2 a second), `too_large` (413, over 25 MB), `heic`, `unsupported_type`, `not_an_image` (415), `paused` (409), `copy_failed` (500).
- `GET /v1/ping` with the same header answers `{ "ok": true, "app": "ShotHop", "version": "...", "name": "<PC name>" }`. Handy in a test shortcut.
- QR 2 holds `{"v":1,"name":"<PC name>","h":"<hostname>.local","ip":["192.168.x.x"],"p":47800,"t":"<token>"}`.

## Known issues and checks

- **The "running" banner in the screenshot.** When Back Tap starts the shortcut, iOS may show a small Shortcuts banner at the top; it can end up in the screenshot. If it does, add **Wait** `1` second right before **Take Screenshot** (step 5).
- **Device Name** may come back as just "iPhone" on recent iOS versions. ShotHop then shows "iPhone" as the sender.
- **The PC's address changed** (a new router, or the PC got a new address): the saved address no longer answers, and the shortcut stops with "Could not connect to the server". Scan QR 2 again: delete `Shortcuts/ShotHop/config.json` in the Files app, or use **Reset iPhone pairing** in ShotHop, then run the shortcut.
- **Office, hotel and guest Wi-Fi** often block devices from reaching each other. Use the iPhone's Personal Hotspot with the PC connected to it.
- Network ranges other than /24 (rare at home): the shortcut's network check compares the first three numbers of the address; if none match, it uses the PC's name.
