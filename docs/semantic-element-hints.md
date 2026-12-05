# Experimental element hints (semantic targeting)

This is a clean-room Clickless feature inspired by observable Homerow and mousemaster behavior, not a port or dependency on either product. Existing grid and free pointer modes remain unchanged.

## Slice 1 (this draft)
Pure Rust snapshot labeling and prefix selection with bounded capacity, deterministic spatial order, negative desktop coordinates, checked bounds, unique opaque IDs, backspace, no-match recovery, cancellation and generation validation. No native click, scan, hook, new dependencies, settings change, or enabled-by-default feature. Tests are supplied but not executed in the authoring environment (no Rust compiler). Generation is a caller contract, not proof that a live target is still valid.

## Slice 2: first native provider, Windows
Use UI Automation on a dedicated worker (COM lifetime/thread ownership), active foreground window only, bounded traversal, batch cached bounds/control type/enabled/offscreen properties. Do not log names or values, read password contents, or enumerate background windows. Filter visible actionable controls and clip to verified monitor bounds; distinguish actionable containers from nested duplicate controls. Handle elevated/protected windows, inaccessible custom canvas, provider timeouts and empty results by returning to the existing grid without input. Use explicit cancellation and discard late results by generation; never block a keyboard hook. A worker timeout is not guaranteed to interrupt a blocked COM call: bound concurrency and abandon stale results, with a helper process considered if needed.

## Slice 3: integration
Opt-in configurable activation, no default shortcut changes until conflict audit. Integrate separate mode with balanced key suppression and release, Esc cancels, backspace clears prefix, invalid keys don't click, no repeat dispatch. Reuse existing overlay frames where compatible; add collision-aware placement without changing actual target bounds. On selection hide overlay and revalidate foreground window, element identity, current visibility, enabled state, coordinates and hit-test before a single explicit action. If invalid, cancel; do not click stale geometry. No automatic coordinate click after failed or uncertain semantic invocation. No implicit fallback action; user deliberately selects grid. For first release choose one activation strategy and test it; action-pattern invocation and physical pointer placement are distinct contracts. Never silently synthesize an action after an uncertain invocation.

## Slice 4: macOS then Linux
macOS AXUIElement, explicit Accessibility permission, per-provider timeouts, existing coordinate conversion tests and AXPress only when supported. Linux AT-SPI with actual app/compositor capabilities, no blanket Wayland support claim. No OCR, screen capture, cloud calls or ML in MVP.

## Acceptance
Core test, fmt, clippy; fixture-provider race tests (late result, stale focus, permission revocation, duplicates, timeout, empty, repeated key, partial prefix, cancellation); native physical Windows mixed-DPI/multi-monitor app matrix including browser, native settings, Electron, elevated window and canvas; keyboard continues normally after every abort; no capture changes in existing modes. Then repeat provider-specific gates for macOS/Linux. Explicit benchmark and screenshots before marketing support claims.

## Sources
- https://homerow.app/
- https://homerow.app/changelog
- https://github.com/petoncle/mousemaster/blob/main/docs/configuration-reference.md
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-cachingforclients
- https://learn.microsoft.com/en-us/windows/win32/winauto/uiauto-threading
- https://developer.apple.com/documentation/applicationservices/axuielement_h
- https://gnome.pages.gitlab.gnome.org/at-spi2-core/libatspi/method.Component.get_extents.html
