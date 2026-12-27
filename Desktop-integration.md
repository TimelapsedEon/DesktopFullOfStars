# Desktop integration decision record • 0.4.0

## Reproducing the problem

Hovering over the bottom-right button can fade a top-level window. Clicking or pressing Win+D can raise the icon host above it, even when it has no taskbar button. A fresh application can return the desktop to its usual position. That sequence fits the reported symptom. It does not establish which operation occurred on a specific PC.

## What this build does

* Ask DWM to exclude the stars from Peek fading. DISALLOW_PEEK controls a taskbar thumbnail preview and addresses a different problem.
* Retain a separate GPU window and a hidden, zero-size reference window. Find the Explorer icon host by looking for SHELLDLL_DefView under the shell or a same-process WorkerW. These class relationships are observed implementation details.
* A UI timer samples ordering every 160 ms. When the desktop moves above both windows, request a position just above its icon host without activation. When the desktop moves back below the reference, lower the stars. A busy message loop may take longer. Expect a possible brief flicker. There is no continuous forced raise.
* Try to restore a minimized layer without activation, skip cloaked windows, and avoid competing with an always-on-top host. Recheck host discovery and re-register the tray after a TaskbarCreated broadcast. If the host cannot be identified, leave conventional desktop ordering in place. A replacement shell needs its own tested adapter.
* No foreign window subclass, foreign process module, private shell message, keyboard hook, cross-process parenting, Explorer restart, shell replacement or elevation is required by this fix. The existing app still uses Windows Shell services for icons, context menus and launching. Its 0.2 menu cleanup targets only the app's legacy per-user registry key.

## Comparison

| Approach | Precedent and fit |
|---|---|
| Exclude from DWM Peek | Documented API, also used by Rainmeter. Addresses hover. |
| Refuse minimization or remove minimize control | Useful for Win+M but does not prevent an icon host moving forward. The build removes the minimize control and checks actual minimized state. |
| Track ordering from outside Explorer | Rainmeter uses a helper and ordered repositioning. This build uses one reference and one visible layer, with no promotion to always-on-top. |
| Watch foreground changes | Rainmeter combines notifications with timers. A foreground event can miss hover or arrive before the shell finishes rearranging. A future optimization if polling proves expensive. |
| Temporarily promote to topmost | More aggressive Rainmeter-like fallback. A missed restore could put a screen-sized surface over normal apps. Excluded here. |
| Permanent always-on-top or per-star topmost windows | Obscures apps or captures unrelated mouse input. |
| External desktop pinning tool | Actual Window Manager documents pin-to-desktop behavior. Private mechanism unknown. Adds another window manager with potentially competing rules. |
| Attach below icons | Lively uses wallpaper windows under WorkerW or Progman on supported layouts. Natural for animation. An icon surface above our scene complicates hit testing and drops. |
| Attach above icons or use a shell-owned popup | Can join input queues across processes, introduce DPI surprises and tie window lifetime to shell restarts. |
| Static wallpaper or wallpaper plus input overlay | Windows wallpaper can preserve an idle snapshot. Stars baked into the image cannot accept drops or show live menus. A second surface can drift or duplicate stars. |
| Native shortcuts with custom icons | Explorer handles Show Desktop naturally. Loses free-form geometry, animated lines and panel behavior, and creates real desktop objects. |
| DWM thumbnails or composition-only rendering | Change visual representation. Still need an appropriately stacked destination and a separate input strategy. |
| Appbar or reserved desktop strip | Appropriate for a dock. Reserves work area and changes the whole-desktop interaction model. |
| Intercept Win+D or replace the corner | Misses other entry points, conflicts with shell customizations, and does not solve Peek. |
| In-process desktop integration | Fences has documented Explorer integration. More control over desktop objects, with shared failure risk. |
| Replace shell entirely | Cairo is a reference for a separate desktop experience. A new shell owns task switching, desktop, tray and recovery decisions. Changing a file manager alone does not transfer those responsibilities. |

## Evidence and limits

Stardock support confirmed Explorer integration in 2020. The historical quick-hide filing describes intercepting desktop list-view events. The more recent container Peek filing describes an Explorer presentation module, desktop host discovery, guidance window, temporary window ordering control and restoration. This is Stardock's own Peek feature. A patent describes possible implementations. It is not proof of the exact code path of a particular Fences build during Windows Show Desktop. No installed Fences binary or live trace was examined.

* [Stardock support, replies 2 and 5](https://forums.stardock.com/502019/fences-doesnt-seem-to-respect-my-default-handler-for-folder-shortcuts)
* [Desktop Management filing](https://patents.google.com/patent/US20110047461A1/en) and [Desktop Container Peek filing](https://patents.google.com/patent/US20240134495A1/en)
* [Microsoft on Show Desktop](https://devblogs.microsoft.com/oldnewthing/20040527-00/?p=39153), [DWM flags](https://learn.microsoft.com/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute), [SetWindowPos](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setwindowpos)
* [Microsoft on cross-process window relationships](https://devblogs.microsoft.com/oldnewthing/20130412-00/?p=4683) and [SetParent DPI behavior](https://learn.microsoft.com/windows/win32/api/winuser/nf-winuser-setparent)
* [Rainmeter ordering](https://github.com/rainmeter/rainmeter/blob/master/Library/System.cpp), [skin implementation](https://github.com/rainmeter/rainmeter/blob/master/Library/Skin.cpp), [a similar disappearance report](https://github.com/rainmeter/rainmeter/issues/377)
* [Lively desktop host](https://github.com/lively-community/lively/blob/master/src/Lively/Lively/Core/WinDesktopCore.cs), [Actual Tools desktop pinning](https://www.actualtools.com/windowmanager/help/features/pintodesktop.php), [Cairo](https://cairoshell.com/), [Shell Launcher](https://learn.microsoft.com/windows/configuration/shell-launcher)

## Windows check without commands

1. Quit the old instance. Extract and launch the new EXE. Leave a star visible and open an ordinary folder window.
2. Hover over the taskbar corner, then move away. Click the corner and open the star before opening another app. Press Win+D twice. The stars should be available while the desktop is shown and stay behind normal windows when switching back.
3. Right-click the tray icon and choose Desktop status. Peek result 0x00000000 means DWM accepted the request. Lifts and returns count positioning requests that succeeded. Opening the tray may itself change desktop state, so check the historical counters and flags.
4. If the stars cover applications, use Toggle Show Desktop protection in the tray or quit. The toggle lasts for this run. There is no need to restart Explorer or change Windows settings.
