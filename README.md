# Desktop Full of Stars

A Windows x64 launcher built in Rust. Every star is a user-created reference. All wallpapers use the same star styling and glass panel. The primary display desktop layer is experimental. This is a first test build, not a drop-in replacement for all Explorer or Fences behavior.

## Try it

Extract the entire portable ZIP, keeping the wallpapers folder beside DesktopFullOfStars.exe. Start the EXE as your regular Windows user. A resizable preview opens with an empty sky. No background, icon visibility, startup entry or registry menu changes on first launch.

1. Right-click the preview and choose **Create Star – Container**. Enter a name and save. Click the new star, then add a file and a folder. The paths can point to different drives. Hover over a member and press Delete to remove only its reference. Windows context-menu operations on members affect the actual files.
2. Add a **Folder** star near the right edge. Browse to a small test directory. Click the star to check inward placement. A panel opens to the right when it fits. F10 lets you prefer the left. Click the same star again or click outside to collapse.
3. Left-drag a star to reposition it. Right-drag from one star to another to connect them. Repeat to unlink. Double-click blank sky to toggle lines. Right-click a star to edit or remove it.
4. A **File** star opens a file, shortcut or executable. **Command** uses Windows ShellExecute with separate program, argument and working directory fields. For example, use notepad.exe and a quoted text file path. There is no implicit shell interpreter. Use only commands and layout files you trust.
5. Press **F10** for panel dimensions, opacity, animations, wallpaper preview, desktop integration and Quit. Changing the preview image leaves Windows alone. The explicit Apply button changes the real wallpaper. Restore it through Windows Personalization. Keep the wallpaper files in place while in use.

## Desktop trial and removal

Choose **Try desktop layer** in settings. The app requests a transparent bottom window across the primary work area and passes empty areas through to Explorer. Desktop mode uses your current Windows wallpaper. If you want a clean sky, use Windows desktop View > Show desktop icons to toggle their visibility manually. Leave Fences installed until testing is complete. Fences may also respond to double clicks.

The tray icon opens settings. Right-click it to create a star, return to preview or quit. Escape closes a dialog or panel, then returns from desktop mode to preview. Alt+F4 closes the focused app. Relaunching starts in preview.

**Add Windows desktop menu** is optional. This adds a per-user submenu under HKCU\\Software\\Classes\\DesktopBackground\\shell\\DesktopFullOfStars. Use **Remove menu** before moving or deleting the EXE. If necessary remove just that key with PowerShell:

    Remove-Item -LiteralPath 'HKCU:\\Software\\Classes\\DesktopBackground\\shell\\DesktopFullOfStars' -Recurse

Settings, positions and paths live in %LOCALAPPDATA%\\DesktopFullOfStars\\sky.json. Back up this file before experimentation. To reset, quit and rename it. No installer, startup service, cloud sync or telemetry.

## Engineering notes

- Rust, eframe/egui and glow use OpenGL. The custom panel draws rounded translucent surfaces with highlight layers. No live backdrop blur. Wallpaper PNGs are independent assets.
- Folder contents are enumerated on a worker and refreshed on directory timestamp changes roughly once per second while open. Only visible rows request Shell icons. A virtual container stores path references. Native right-click menus are requested from IContextMenu. Some third-party dynamic submenus may not work.
- Preview mouse and layout tests are headless on Linux with mocked OS boundaries. Windows Shell behavior, OpenGL transparency, tray recovery, DPI, Win+D, desktop stacking and coexistence with other shell software require native validation. Desktop click detection samples the mouse and can miss rapid transitions. Placement through the tray or Explorer menu is approximate. Drag to refine.
- Single primary display. No automatic icon import, multi-select, item drag/drop, physical file management shortcuts, recursive navigation inside panels or subordinate constellations. Folder items open in their associated Windows application. Animated effects request periodic repaints. No hardware benchmarks yet.

## Local builds

Install stable Rust with an x64 Windows toolchain. Run build.ps1 from PowerShell. The script runs tests, creates dist/DesktopFullOfStars and packages it. No GitHub Actions required. Tested cross-build toolchain is Rust 1.88.0 with MinGW-w64. On Linux run cargo test --locked for the model and headless interaction tests, then cargo build --locked --release --target x86_64-pc-windows-gnu with a matching linker installed.
