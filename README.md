# Desktop Full of Stars 0.4.0

A Windows x64 desktop launcher built in Rust with egui and OpenGL. All stars are user-created. Wallpapers are ordinary PNGs independent of the layout.

## Show Desktop and Aero Peek

Protection runs automatically. Right-click the tray icon for **Desktop status** or **Toggle Show Desktop protection**. See [Desktop integration](Desktop-integration.md) for the design tradeoffs, native Windows test steps and remaining limitations.

## First run or upgrade

1. Quit the previous version through its tray icon. Extract the ZIP into a permanent location, keeping wallpapers beside DesktopFullOfStars.exe. Run as your regular Windows user so Explorer can drag items to it.
2. The app starts on the primary desktop with the existing wallpaper. It creates a tray icon and removes the old 0.2.x per-user desktop submenu on desktop launch. It requests a transparent bottom tool window excluded from Alt+Tab and the taskbar. No startup service or Explorer replacement. Existing desktop icons and Fences remain under your control.
3. Hold **Alt**, then right-click empty desktop space. Choose **File**, **Folder**, **Command** or **Container**. The tray icon also offers these commands. Plain right-click stays with Explorer. In Settings you can choose Ctrl, Shift, Alt+Shift or Disabled instead. The layer samples modifier state to enable mouse input, so hold the key just before clicking. Other desktop shortcuts using the same modifier may conflict. Choose a clear patch of desktop away from icons.
4. Drop one or several files and folders from Explorer into the open panel. This adds references without moving originals. Hover a tile and press Delete to unlink it. Native Windows context-menu operations affect the real files.
5. The panel sizes itself to its contents, scrolls larger collections, and flips inward near edges. Drag the marked bottom corner away from the star to set a custom size for that panel. Double-click the grip to return to automatic sizing.
6. A **Folder** star follows a real directory. Drops only populate virtual containers. A **File** star opens the associated file or executable. A **Command** star accepts a program, arguments and working directory. Only use trusted commands and layouts.
7. Left-drag to position a star. Right-drag between stars to link or unlink. Double-click blank desktop to toggle connections. Right-click a star to edit or remove. A blank desktop drop never creates stars.

## Controls and removal

Left-click the tray icon to open settings. Right-click it to quit. F10 works with the layer focused. Escape dismisses a panel or dialog. Start with the optional --preview argument for windowed diagnostics after quitting the running instance. Settings lets you select and explicitly apply a Windows wallpaper. Restore previous wallpaper using Windows Personalization.

Hover over a panel to reveal a left-aligned title and right-aligned close button. Double-click a live folder title to open it in Explorer. Settings includes always-visible headers, Windows font choices when installed, text size, opacity and corner radius. Existing layouts retain their previous opacity. Try 48% for the new translucent look.

If the automatic cleanup fails, remove the obsolete 0.2.x submenu with PowerShell:

    Remove-Item -LiteralPath 'HKCU\Software\Classes\DesktopBackground\shell\DesktopFullOfStars' -Recurse

The layout lives at %LOCALAPPDATA%\DesktopFullOfStars\sky.json. Back it up before testing. Old star positions, connections and references load directly. Old global panel dimensions are ignored.

## Validation and limitations

Cross-compiled for x64 Windows with Rust 1.88 and MinGW-w64. Twelve Linux tests cover geometry, graph edits, persistence, migration headless pointer/drop/resize events and simulated desktop ordering transitions. Native Windows Explorer drag-and-drop, modifier timing, GPU transparency, Win+D behavior, DPI and interactions with Fences still require Windows validation. The desktop surface is an independent tool window. It does not inject into Explorer or automatically hide desktop icons. Fences can also consume double-clicks.

Folder enumeration runs on a worker and refreshes on directory timestamp changes. Members open via Windows Shell. Third-party context menu extensions may have limitations. No live background blur, drag-out, internal reordering or physical file transfers. Primary monitor only.

## Local builds

On Windows run build.ps1 with Rust installed. For Linux use cargo test --locked and cargo build --locked --release --target x86_64-pc-windows-gnu with a matching linker. No GitHub Actions required.
