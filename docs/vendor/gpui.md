---
source: "https://docs.rs/gpui/latest/gpui/"
corpus_source: "https://docs.rs/gpui/latest/gpui/"
acquisition: html
scope: crawl
fetched_resources: 21
depth: 3
pages: 21
fetched: 2026-07-22T12:44:29Z
generated_by: search2md-rs
---

<a id="p1"></a>
# gpui - Rust
<https://docs.rs/gpui/latest/gpui/>

Expand description
## [§](#welcome-to-gpui)Welcome to GPUI!
GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework
for Rust, designed to support a wide variety of applications.
### [§](#getting-started)Getting Started
GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You’ll also need to use the latest version of stable Rust and be on macOS or Linux. Add the following to your `Cargo.toml`:
```toml
gpui = { version = "*" }
```
* [Ownership and data flow](https://docs.rs/gpui/latest/gpui/src/_ownership_and_data_flow.rs)
Everything in GPUI starts with an `Application`. You can create one with `Application::new()`, and kick off your application by passing a callback to `Application::run()`. Inside this callback, you can create a new window with `App::open\_window()`, and register your first root view. See [gpui.rs](https://www.gpui.rs/) for a complete example.
#### [§](#dependencies)Dependencies
GPUI has various system dependencies that it needs in order to work.
##### [§](#macos)macOS
On macOS, GPUI uses Metal for rendering. In order to use Metal, you need to do the following:
* Install [Xcode](https://apps.apple.com/us/app/xcode/id497799835?mt=12) from the macOS App Store, or from the [Apple Developer](https://developer.apple.com/download/all/) website. Note this requires a developer account.
>
> Ensure you launch Xcode after installing, and install the macOS components, which is the default option.
>
* Install [Xcode command line tools](https://developer.apple.com/xcode/resources/)
```bash
xcode-select --install
```
* Ensure that the Xcode command line tools are using your newly installed copy of Xcode:
```bash
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
```
### [§](#the-big-picture)The Big Picture
GPUI offers three different [registers](https://en.wikipedia.org/wiki/Register_(sociolinguistics)) depending on your needs:
* State management and communication with `Entity`’s. Whenever you need to store application state that communicates between different parts of your application, you’ll want to use GPUI’s entities. Entities are owned by GPUI and are only accessible through an owned smart pointer similar to an `Rc`. See the `app::context` module for more information.
* High level, declarative UI with views. All UI in GPUI starts with a view. A view is simply an `Entity` that can be rendered, by implementing the `Render` trait. At the start of each frame, GPUI will call this render method on the root view of a given window. Views build a tree of `elements`, lay them out and style them with a tailwind-style API, and then give them to GPUI to turn into pixels. See the `div` element for an all purpose swiss-army knife of rendering.
* Low level, imperative UI with Elements. Elements are the building blocks of UI in GPUI, and they provide a nice wrapper around an imperative API that provides as much flexibility and control as you need. Elements have total control over how they and their child elements are rendered and can be used for making efficient views into large lists, implement custom layouting for a code editor, and anything else you can think of. See the `element` module for more information.
Each of these registers has one or more corresponding contexts that can be accessed from all GPUI services. This context is your main interface to GPUI, and is used extensively throughout the framework.
### [§](#other-resources)Other Resources
In addition to the systems above, GPUI provides a range of smaller services that are useful for building complex applications:
* Actions are user-defined structs that are used for converting keystrokes into logical operations in your UI. Use this for implementing keyboard shortcuts, such as cmd-q. See the `action` module for more information.
* Platform services, such as `quit the app` or `open a URL` are available as methods on the `app::App`.
* An async executor that is integrated with the platform’s event loop. See the `executor` module for more information.,
* The `[gpui::test]` macro provides a convenient way to write tests for your GPUI applications. Tests also have their own kind of context, a `TestAppContext` which provides ways of simulating common platform input. See `app::test\_context` and `test` modules for more details.
Currently, the best way to learn about these APIs is to read the Zed source code, ask us about it at a fireside hack, or drop a question in the [Zed Discord](https://zed.dev/community-links). We’re working on improving the documentation, creating more examples, and will be publishing more guides to GPUI on our [blog](https://zed.dev/blog).
`pub use [http\_client](https://docs.rs/gpui_http_client/0.2.2/x86_64-unknown-linux-gnu/gpui_http_client/index.html);`[\_ownership\_and\_data\_flow](https://docs.rs/gpui/latest/gpui/_ownership_and_data_flow/index.html)In GPUI, every model or view in the application is actually owned by a single top-level object called the `App`. When a new entity or view is created (referred to collectively as *entities*), the application is given ownership of their state to enable their participation in a variety of app services and interaction with other entities.[colors](https://docs.rs/gpui/latest/gpui/colors/index.html)The default colors used by GPUI.[inspector\_reflection](https://docs.rs/gpui/latest/gpui/inspector_reflection/index.html)Provides definitions used by `#[derive\_inspector\_reflection]`.[prelude](https://docs.rs/gpui/latest/gpui/prelude/index.html)The GPUI prelude is a collection of traits and types that are widely used
throughout the library. It is recommended to import this prelude into your
application to avoid having to import each trait individually.[styled\_reflection](https://docs.rs/gpui/latest/gpui/styled_reflection/index.html)Implements function reflection[actions](https://docs.rs/gpui/latest/gpui/macro.actions.html)Defines and registers unit structs that can be used as actions. For more complex data types, derive `Action`.[border\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.border_style_methods.html)Generates methods for border styles.[box\_shadow\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.box_shadow_style_methods.html)Generates methods for box shadow styles.[cursor\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.cursor_style_methods.html)Generates methods for cursor styles.[margin\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.margin_style_methods.html)Generates methods for margin styles.[overflow\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.overflow_style_methods.html)Generates methods for overflow styles.[padding\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.padding_style_methods.html)Generates methods for padding styles.[position\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.position_style_methods.html)Generates methods for position styles.[register\_action](https://docs.rs/gpui/latest/gpui/macro.register_action.html)This can be used to register an action with the GPUI runtime when you want to manually implement
the `Action` trait. Typically you should use the `Action` derive macro or `actions!` macro
instead.[visibility\_style\_methods](https://docs.rs/gpui/latest/gpui/macro.visibility_style_methods.html)Generates methods for visibility styles.[Anchored](https://docs.rs/gpui/latest/gpui/struct.Anchored.html)An anchored element that can be used to display UI that
will avoid overflowing the window bounds.[AnchoredState](https://docs.rs/gpui/latest/gpui/struct.AnchoredState.html)The state that the anchored element element uses to track its children.[Animation](https://docs.rs/gpui/latest/gpui/struct.Animation.html)An animation that can be applied to an element.[AnimationElement](https://docs.rs/gpui/latest/gpui/struct.AnimationElement.html)A GPUI element that applies an animation to another element[AnyDrag](https://docs.rs/gpui/latest/gpui/struct.AnyDrag.html)Contains state associated with an active drag operation, started by dragging an element
within the window or by dragging into the app from the underlying platform.[AnyElement](https://docs.rs/gpui/latest/gpui/struct.AnyElement.html)A dynamically typed element that can be used to store any element type.[AnyEntity](https://docs.rs/gpui/latest/gpui/struct.AnyEntity.html)A dynamically typed reference to a entity, which can be downcast into a `Entity\<T\>`.[AnyImageCache](https://docs.rs/gpui/latest/gpui/struct.AnyImageCache.html)A dynamically typed image cache, which can be used to store any image cache[AnyTooltip](https://docs.rs/gpui/latest/gpui/struct.AnyTooltip.html)Contains state associated with a tooltip. You’ll only need this struct if you’re implementing
tooltip behavior on a custom element. Otherwise, use [Div::tooltip](https://docs.rs/gpui/latest/gpui/struct.Interactivity.html#method.tooltip).[AnyView](https://docs.rs/gpui/latest/gpui/struct.AnyView.html)A dynamically-typed handle to a view, which can be downcast to a [Entity](https://docs.rs/gpui/latest/gpui/struct.Entity.html) for a specific type.[AnyWeakEntity](https://docs.rs/gpui/latest/gpui/struct.AnyWeakEntity.html)A type erased, weak reference to a entity.[AnyWeakView](https://docs.rs/gpui/latest/gpui/struct.AnyWeakView.html)A weak, dynamically-typed view handle that does not prevent the view from being released.[AnyWindowHandle](https://docs.rs/gpui/latest/gpui/struct.AnyWindowHandle.html)A handle to a window with any root view type, which can be downcast to a window with a specific root view type.[App](https://docs.rs/gpui/latest/gpui/struct.App.html)Contains the state of the full application, and passed as a reference to a variety of callbacks.
Other [Context](https://docs.rs/gpui/latest/gpui/struct.Context.html) derefs to this type.
You need a reference to an `App` to access the state of a [Entity](https://docs.rs/gpui/latest/gpui/struct.Entity.html).[Application](https://docs.rs/gpui/latest/gpui/struct.Application.html)A reference to a GPUI application, typically constructed in the `main` function of your app.
You won’t interact with this type much outside of initial configuration and startup.[ArenaClearNeeded](https://docs.rs/gpui/latest/gpui/struct.ArenaClearNeeded.html)Returned when the element arena has been used and so must be cleared before the next draw.[AsyncApp](https://docs.rs/gpui/latest/gpui/struct.AsyncApp.html)An async-friendly version of [App](https://docs.rs/gpui/latest/gpui/struct.App.html) with a static lifetime so it can be held across `await` points in async code.
You’re provided with an instance when calling [App::spawn](https://docs.rs/gpui/latest/gpui/struct.App.html#method.spawn), and you can also create one with [App::to\_async](https://docs.rs/gpui/latest/gpui/struct.App.html#method.to_async).
Internally, this holds a weak reference to an `App`, so its methods are fallible to protect against cases where the [App](https://docs.rs/gpui/latest/gpui/struct.App.html) is dropped.[AsyncWindowContext](https://docs.rs/gpui/latest/gpui/struct.AsyncWindowContext.html)A cloneable, owned handle to the application context,
composed with the window associated with the current task.[Background](https://docs.rs/gpui/latest/gpui/struct.Background.html)A background color, which can be either a solid color or a linear gradient.[BackgroundExecutor](https://docs.rs/gpui/latest/gpui/struct.BackgroundExecutor.html)A pointer to the executor that is currently running,
for spawning background tasks.[BindingIndex](https://docs.rs/gpui/latest/gpui/struct.BindingIndex.html)Index of a binding within a keymap.[Boundary](https://docs.rs/gpui/latest/gpui/struct.Boundary.html)A boundary between two lines of text.[Bounds](https://docs.rs/gpui/latest/gpui/struct.Bounds.html)Represents a rectangular area in a 2D space with an origin point and a size.[BoundsRefinement](https://docs.rs/gpui/latest/gpui/struct.BoundsRefinement.html)A refinable version of [`#ident`], see that documentation for details.[BoxShadow](https://docs.rs/gpui/latest/gpui/struct.BoxShadow.html)The possible values of the box-shadow property[Canvas](https://docs.rs/gpui/latest/gpui/struct.Canvas.html)A canvas element, meant for accessing the low level paint API without defining a whole
custom element[Capslock](https://docs.rs/gpui/latest/gpui/struct.Capslock.html)The state of the capslock key at some point in time[Cascade](https://docs.rs/gpui/latest/gpui/struct.Cascade.html)A cascade of refinements that can be merged in priority order.[CascadeSlot](https://docs.rs/gpui/latest/gpui/struct.CascadeSlot.html)A handle to a specific slot in a cascade.[ClipboardItem](https://docs.rs/gpui/latest/gpui/struct.ClipboardItem.html)A clipboard item that should be copied to the clipboard[ClipboardString](https://docs.rs/gpui/latest/gpui/struct.ClipboardString.html)A clipboard item that should be copied to the clipboard[ContentMask](https://docs.rs/gpui/latest/gpui/struct.ContentMask.html)Indicates which region of the window is visible. Content falling outside of this mask will not be
rendered. Currently, only rectangular content masks are supported, but we give the mask its own type
to leave room to support more complex shapes in the future.[Context](https://docs.rs/gpui/latest/gpui/struct.Context.html)The app context, with specialized behavior for the given entity.[ContextEntry](https://docs.rs/gpui/latest/gpui/struct.ContextEntry.html)An entry in a KeyContext[Corners](https://docs.rs/gpui/latest/gpui/struct.Corners.html)Represents the corners of a box in a 2D space, such as border radius.[CornersRefinement](https://docs.rs/gpui/latest/gpui/struct.CornersRefinement.html)A refinable version of [`#ident`], see that documentation for details.[DebugBelow](https://docs.rs/gpui/latest/gpui/struct.DebugBelow.html)Use this struct for interfacing with the ‘debug\_below’ styling from your own elements.
If a parent element has this style set on it, then this struct will be set as a global in
GPUI.[DecorationRun](https://docs.rs/gpui/latest/gpui/struct.DecorationRun.html)Set the text decoration for a run of text.[Deferred](https://docs.rs/gpui/latest/gpui/struct.Deferred.html)An element which delays the painting of its child until after all of
its ancestors, while keeping its layout as part of the current element tree.[DeferredScrollToItem](https://docs.rs/gpui/latest/gpui/struct.DeferredScrollToItem.html)[DevicePixels](https://docs.rs/gpui/latest/gpui/struct.DevicePixels.html)Represents physical pixels on the display.[DismissEvent](https://docs.rs/gpui/latest/gpui/struct.DismissEvent.html)Emitted by implementers of [`ManagedView`](https://docs.rs/gpui/latest/gpui/trait.ManagedView.html) to indicate the view should be dismissed, such as when a view is presented as a modal.[DisplayId](https://docs.rs/gpui/latest/gpui/struct.DisplayId.html)An opaque identifier for a hardware display[Div](https://docs.rs/gpui/latest/gpui/struct.Div.html)A [`Div`](https://docs.rs/gpui/latest/gpui/struct.Div.html) element, the all-in-one element for building complex UIs in GPUI[DivFrameState](https://docs.rs/gpui/latest/gpui/struct.DivFrameState.html)A frame state for a `Div` element, which contains layout IDs for its children.[DivInspectorState](https://docs.rs/gpui/latest/gpui/struct.DivInspectorState.html)Interactivity state displayed an manipulated in the inspector.[DragMoveEvent](https://docs.rs/gpui/latest/gpui/struct.DragMoveEvent.html)An event for when a drag is moving over this element, with the given state type.[Drawable](https://docs.rs/gpui/latest/gpui/struct.Drawable.html)A wrapper around an implementer of [`Element`](https://docs.rs/gpui/latest/gpui/trait.Element.html) that allows it to be drawn in a window.[DummyKeyboardMapper](https://docs.rs/gpui/latest/gpui/struct.DummyKeyboardMapper.html)A dummy implementation of the platform keyboard mapper[Edges](https://docs.rs/gpui/latest/gpui/struct.Edges.html)Represents the edges of a box in a 2D space, such as padding or margin.[EdgesRefinement](https://docs.rs/gpui/latest/gpui/struct.EdgesRefinement.html)A refinable version of [`#ident`], see that documentation for details.[ElementClickedState](https://docs.rs/gpui/latest/gpui/struct.ElementClickedState.html)Whether or not the element or a group that contains it is clicked by the mouse.[ElementInputHandler](https://docs.rs/gpui/latest/gpui/struct.ElementInputHandler.html)The canonical implementation of [`crate::PlatformInputHandler`]. Call [`Window::handle\_input`](https://docs.rs/gpui/latest/gpui/struct.Window.html#method.handle_input)
with an instance during your element’s paint.[Empty](https://docs.rs/gpui/latest/gpui/struct.Empty.html)The empty element, which renders nothing.[EmptyView](https://docs.rs/gpui/latest/gpui/struct.EmptyView.html)A view that renders nothing[Entity](https://docs.rs/gpui/latest/gpui/struct.Entity.html)A strong, well-typed reference to a struct which is managed
by GPUI[EntityId](https://docs.rs/gpui/latest/gpui/struct.EntityId.html)A unique identifier for a entity across the application.[ExternalPaths](https://docs.rs/gpui/latest/gpui/struct.ExternalPaths.html)A collection of paths from the platform, such as from a file drop.[FallbackPromptRenderer](https://docs.rs/gpui/latest/gpui/struct.FallbackPromptRenderer.html)The default GPUI fallback for rendering prompts, when the platform doesn’t support it.[FillOptions](https://docs.rs/gpui/latest/gpui/struct.FillOptions.html)Parameters for the fill tessellator.[FocusHandle](https://docs.rs/gpui/latest/gpui/struct.FocusHandle.html)A handle which can be used to track and manipulate the focused element in a window.[FocusId](https://docs.rs/gpui/latest/gpui/struct.FocusId.html)A globally unique identifier for a focusable element.[FocusOutEvent](https://docs.rs/gpui/latest/gpui/struct.FocusOutEvent.html)This is provided when subscribing for `Context::on\_focus\_out` events.[Font](https://docs.rs/gpui/latest/gpui/struct.Font.html)The configuration details for identifying a specific font.[FontFallbacks](https://docs.rs/gpui/latest/gpui/struct.FontFallbacks.html)The fallback fonts that can be configured for a given font.
Fallback fonts family names are stored here.[FontFamilyId](https://docs.rs/gpui/latest/gpui/struct.FontFamilyId.html)An opaque identifier for a specific font family.[FontFeatures](https://docs.rs/gpui/latest/gpui/struct.FontFeatures.html)The OpenType features that can be configured for a given font.[FontId](https://docs.rs/gpui/latest/gpui/struct.FontId.html)An opaque identifier for a specific font.[FontMetrics](https://docs.rs/gpui/latest/gpui/struct.FontMetrics.html)A struct for storing font metrics.
It is used to define the measurements of a typeface.[FontRun](https://docs.rs/gpui/latest/gpui/struct.FontRun.html)A run of text with a single font.[FontWeight](https://docs.rs/gpui/latest/gpui/struct.FontWeight.html)The degree of blackness or stroke thickness of a font. This value ranges from 100.0 to 900.0,
with 400.0 as normal.[ForegroundExecutor](https://docs.rs/gpui/latest/gpui/struct.ForegroundExecutor.html)A pointer to the executor that is currently running,
for spawning tasks on the main thread.[GlobalElementId](https://docs.rs/gpui/latest/gpui/struct.GlobalElementId.html)A globally unique identifier for an element, used to track state across frames.[GlyphId](https://docs.rs/gpui/latest/gpui/struct.GlyphId.html)An identifier for a specific glyph, as returned by [`WindowTextSystem::layout\_line`](https://docs.rs/gpui/latest/gpui/struct.WindowTextSystem.html#method.layout_line).[GpuSpecs](https://docs.rs/gpui/latest/gpui/struct.GpuSpecs.html)Information about the GPU GPUI is running on.[GpuiBorrow](https://docs.rs/gpui/latest/gpui/struct.GpuiBorrow.html)A mutable reference to an entity owned by GPUI[GridLocation](https://docs.rs/gpui/latest/gpui/struct.GridLocation.html)A location in a grid layout.[GroupStyle](https://docs.rs/gpui/latest/gpui/struct.GroupStyle.html)The styling information for a given group.[HighlightStyle](https://docs.rs/gpui/latest/gpui/struct.HighlightStyle.html)A highlight style to apply, similar to a `TextStyle` except
for a single font, uniformly sized and spaced text.[Hitbox](https://docs.rs/gpui/latest/gpui/struct.Hitbox.html)A rectangular region that potentially blocks hitboxes inserted prior.
See [Window::insert\_hitbox](https://docs.rs/gpui/latest/gpui/struct.Window.html#method.insert_hitbox) for more details.[HitboxId](https://docs.rs/gpui/latest/gpui/struct.HitboxId.html)An identifier for a [Hitbox](https://docs.rs/gpui/latest/gpui/struct.Hitbox.html) which also includes [HitboxBehavior](https://docs.rs/gpui/latest/gpui/enum.HitboxBehavior.html).[Hsla](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)An HSLA color[Image](https://docs.rs/gpui/latest/gpui/struct.Image.html)An image, with a format and certain bytes[ImageCacheElement](https://docs.rs/gpui/latest/gpui/struct.ImageCacheElement.html)An image cache element.[ImageFormatIter](https://docs.rs/gpui/latest/gpui/struct.ImageFormatIter.html)An iterator over the variants of [ImageFormat](https://docs.rs/gpui/latest/gpui/enum.ImageFormat.html)[ImageId](https://docs.rs/gpui/latest/gpui/struct.ImageId.html)A unique identifier for the image cache[ImageStyle](https://docs.rs/gpui/latest/gpui/struct.ImageStyle.html)The style of an image element.[Img](https://docs.rs/gpui/latest/gpui/struct.Img.html)An image element.[ImgLayoutState](https://docs.rs/gpui/latest/gpui/struct.ImgLayoutState.html)The image layout state between frames[Inspector](https://docs.rs/gpui/latest/gpui/struct.Inspector.html)Manages inspector state - which element is currently selected and whether the inspector is
in picking mode.[InspectorElementId](https://docs.rs/gpui/latest/gpui/struct.InspectorElementId.html)A unique identifier for an element that can be inspected.[InspectorElementPath](https://docs.rs/gpui/latest/gpui/struct.InspectorElementPath.html)`GlobalElementId` qualified by source location of element construction.[InteractiveElementState](https://docs.rs/gpui/latest/gpui/struct.InteractiveElementState.html)The per-frame state of an interactive element. Used for tracking stateful interactions like clicks
and scroll offsets.[InteractiveText](https://docs.rs/gpui/latest/gpui/struct.InteractiveText.html)A text element that can be interacted with.[Interactivity](https://docs.rs/gpui/latest/gpui/struct.Interactivity.html)The interactivity struct. Powers all of the general-purpose
interactivity in the `Div` element.[InvalidKeystrokeError](https://docs.rs/gpui/latest/gpui/struct.InvalidKeystrokeError.html)Error type for `Keystroke::parse`. This is used instead of `anyhow::Error` so that Zed can use
markdown to display it.[ItemSize](https://docs.rs/gpui/latest/gpui/struct.ItemSize.html)The size of the item and its contents.[KeyBinding](https://docs.rs/gpui/latest/gpui/struct.KeyBinding.html)A keybinding and its associated metadata, from the keymap.[KeyBindingMetaIndex](https://docs.rs/gpui/latest/gpui/struct.KeyBindingMetaIndex.html)A unique identifier for retrieval of metadata associated with a key binding.
Intended to be used as an index or key into a user-defined store of metadata
associated with the binding, such as the source of the binding.[KeyContext](https://docs.rs/gpui/latest/gpui/struct.KeyContext.html)A datastructure for resolving whether an action should be dispatched
at this point in the element tree. Contains a set of identifiers
and/or key value pairs representing the current context for the
keymap.[KeyDownEvent](https://docs.rs/gpui/latest/gpui/struct.KeyDownEvent.html)The key down event equivalent for the platform.[KeyUpEvent](https://docs.rs/gpui/latest/gpui/struct.KeyUpEvent.html)The key up event equivalent for the platform.[KeybindingKeystroke](https://docs.rs/gpui/latest/gpui/struct.KeybindingKeystroke.html)Represents a keystroke that can be used in keybindings and displayed to the user.[KeyboardClickEvent](https://docs.rs/gpui/latest/gpui/struct.KeyboardClickEvent.html)A click event that was generated by a keyboard button being pressed and released.[Keymap](https://docs.rs/gpui/latest/gpui/struct.Keymap.html)A collection of key bindings for the user’s application.[KeymapVersion](https://docs.rs/gpui/latest/gpui/struct.KeymapVersion.html)An opaque identifier of which version of the keymap is currently active.
The keymap’s version is changed whenever bindings are added or removed.[Keystroke](https://docs.rs/gpui/latest/gpui/struct.Keystroke.html)A keystroke and associated metadata generated by the platform[KeystrokeEvent](https://docs.rs/gpui/latest/gpui/struct.KeystrokeEvent.html)A keystroke event, and potentially the associated action[LayoutId](https://docs.rs/gpui/latest/gpui/struct.LayoutId.html)A unique identifier for a layout node, generated when requesting a layout from Taffy[LineLayout](https://docs.rs/gpui/latest/gpui/struct.LineLayout.html)A laid out and styled line of text[LineWrapper](https://docs.rs/gpui/latest/gpui/struct.LineWrapper.html)The GPUI line wrapper, used to wrap lines of text to a given width.[LineWrapperHandle](https://docs.rs/gpui/latest/gpui/struct.LineWrapperHandle.html)A handle into the text system, which can be used to compute the wrapped layout of text[LinearColorStop](https://docs.rs/gpui/latest/gpui/struct.LinearColorStop.html)A color stop in a linear gradient.[List](https://docs.rs/gpui/latest/gpui/struct.List.html)A list element[ListOffset](https://docs.rs/gpui/latest/gpui/struct.ListOffset.html)An offset into the list’s items, in terms of the item index and the number
of pixels off the top left of the item.[ListPrepaintState](https://docs.rs/gpui/latest/gpui/struct.ListPrepaintState.html)Frame state used by the [List](https://docs.rs/gpui/latest/gpui/struct.List.html) element after layout.[ListScrollEvent](https://docs.rs/gpui/latest/gpui/struct.ListScrollEvent.html)A scroll event that has been converted to be in terms of the list’s items.[ListState](https://docs.rs/gpui/latest/gpui/struct.ListState.html)The list state that views must hold on behalf of the list element.[Menu](https://docs.rs/gpui/latest/gpui/struct.Menu.html)A menu of the application, either a main menu or a submenu[Modifiers](https://docs.rs/gpui/latest/gpui/struct.Modifiers.html)The state of the modifier keys at some point in time[ModifiersChangedEvent](https://docs.rs/gpui/latest/gpui/struct.ModifiersChangedEvent.html)The modifiers changed event equivalent for the platform.[MouseClickEvent](https://docs.rs/gpui/latest/gpui/struct.MouseClickEvent.html)A click event, generated when a mouse button is pressed and released.[MouseDownEvent](https://docs.rs/gpui/latest/gpui/struct.MouseDownEvent.html)A mouse down event from the platform[MouseExitEvent](https://docs.rs/gpui/latest/gpui/struct.MouseExitEvent.html)A mouse exit event from the platform, generated when the mouse leaves the window.[MouseMoveEvent](https://docs.rs/gpui/latest/gpui/struct.MouseMoveEvent.html)A mouse move event from the platform[MouseUpEvent](https://docs.rs/gpui/latest/gpui/struct.MouseUpEvent.html)A mouse up event from the platform[NoAction](https://docs.rs/gpui/latest/gpui/struct.NoAction.html)Action with special handling which unbinds the keybinding this is associated with,
if it is the highest precedence match.[OsMenu](https://docs.rs/gpui/latest/gpui/struct.OsMenu.html)OS menus are menus that are recognized by the operating system
This allows the operating system to provide specialized items for
these menus[OwnedMenu](https://docs.rs/gpui/latest/gpui/struct.OwnedMenu.html)A menu of the application, either a main menu or a submenu[OwnedOsMenu](https://docs.rs/gpui/latest/gpui/struct.OwnedOsMenu.html)OS menus are menus that are recognized by the operating system
This allows the operating system to provide specialized items for
these menus[PaintQuad](https://docs.rs/gpui/latest/gpui/struct.PaintQuad.html)A rectangle to be rendered in the window at the given position and size.
Passed as an argument [`Window::paint\_quad`](https://docs.rs/gpui/latest/gpui/struct.Window.html#method.paint_quad).[Path](https://docs.rs/gpui/latest/gpui/struct.Path.html)A line made up of a series of vertices and control points.[PathBuilder](https://docs.rs/gpui/latest/gpui/struct.PathBuilder.html)A [`Path`](https://docs.rs/gpui/latest/gpui/struct.Path.html) builder.[PathPromptOptions](https://docs.rs/gpui/latest/gpui/struct.PathPromptOptions.html)The options that can be configured for a file dialog prompt[Percentage](https://docs.rs/gpui/latest/gpui/struct.Percentage.html)A type representing a percentage value.[Pixels](https://docs.rs/gpui/latest/gpui/struct.Pixels.html)Represents a length in pixels, the base unit of measurement in the UI framework.[Point](https://docs.rs/gpui/latest/gpui/struct.Point.html)Describes a location in a 2D cartesian space.[PointRefinement](https://docs.rs/gpui/latest/gpui/struct.PointRefinement.html)A refinable version of [`#ident`], see that documentation for details.[PromptHandle](https://docs.rs/gpui/latest/gpui/struct.PromptHandle.html)A handle to a prompt that can be used to interact with it.[PromptResponse](https://docs.rs/gpui/latest/gpui/struct.PromptResponse.html)The event emitted when a prompt’s option is selected.
The usize is the index of the selected option, from the actions
passed to the prompt.[Radians](https://docs.rs/gpui/latest/gpui/struct.Radians.html)Represents an angle in Radians[Rems](https://docs.rs/gpui/latest/gpui/struct.Rems.html)Represents a length in rems, a unit based on the font-size of the window, which can be assigned with [`Window::set\_rem\_size`](https://docs.rs/gpui/latest/gpui/struct.Window.html#method.set_rem_size).[RenderImage](https://docs.rs/gpui/latest/gpui/struct.RenderImage.html)A cached and processed image, in BGRA format[RenderablePromptHandle](https://docs.rs/gpui/latest/gpui/struct.RenderablePromptHandle.html)A prompt handle capable of being rendered in a window.[Reservation](https://docs.rs/gpui/latest/gpui/struct.Reservation.html)Returned by [Context::reserve\_entity](https://docs.rs/gpui/latest/gpui/struct.Context.html#method.reserve_entity) to later be passed to [Context::insert\_entity](https://docs.rs/gpui/latest/gpui/struct.Context.html#method.insert_entity).
Allows you to obtain the [EntityId](https://docs.rs/gpui/latest/gpui/struct.EntityId.html) for a entity before it is created.[RetainAllImageCache](https://docs.rs/gpui/latest/gpui/struct.RetainAllImageCache.html)An implementation of ImageCache, that uses an LRU caching strategy to unload images when the cache is full[RetainAllImageCacheProvider](https://docs.rs/gpui/latest/gpui/struct.RetainAllImageCacheProvider.html)A provider struct for creating a retain-all image cache inline[Rgba](https://docs.rs/gpui/latest/gpui/struct.Rgba.html)An RGBA color[ScaledPixels](https://docs.rs/gpui/latest/gpui/struct.ScaledPixels.html)Represents scaled pixels that take into account the device’s scale factor.[Scope](https://docs.rs/gpui/latest/gpui/struct.Scope.html)Scope manages a set of tasks that are enqueued and waited on together. See [`BackgroundExecutor::scoped`](https://docs.rs/gpui/latest/gpui/struct.BackgroundExecutor.html#method.scoped).[ScreenCaptureFrame](https://docs.rs/gpui/latest/gpui/struct.ScreenCaptureFrame.html)A frame of video captured from a screen.[ScrollAnchor](https://docs.rs/gpui/latest/gpui/struct.ScrollAnchor.html)Represents an element that can be scrolled *to* in its parent element.
Contrary to [ScrollHandle::scroll\_to\_active\_item](https://docs.rs/gpui/latest/gpui/struct.ScrollHandle.html#method.scroll_to_active_item), an anchored element does not have to be an immediate child of the parent.[ScrollHandle](https://docs.rs/gpui/latest/gpui/struct.ScrollHandle.html)A handle to the scrollable aspects of an element.
Used for accessing scroll state, like the current scroll offset,
and for mutating the scroll state, like scrolling to a specific child.[ScrollWheelEvent](https://docs.rs/gpui/latest/gpui/struct.ScrollWheelEvent.html)A mouse wheel event from the platform[SemanticVersion](https://docs.rs/gpui/latest/gpui/struct.SemanticVersion.html)A [semantic version](https://semver.org/) number.[ShapedGlyph](https://docs.rs/gpui/latest/gpui/struct.ShapedGlyph.html)A single glyph, ready to paint.[ShapedLine](https://docs.rs/gpui/latest/gpui/struct.ShapedLine.html)A line of text that has been shaped and decorated.[ShapedRun](https://docs.rs/gpui/latest/gpui/struct.ShapedRun.html)A run of text that has been shaped .[SharedString](https://docs.rs/gpui/latest/gpui/struct.SharedString.html)A shared string is an immutable string that can be cheaply cloned in GPUI
tasks. Essentially an abstraction over an `Arc\<str\>` and `&'static str`,[SharedUri](https://docs.rs/gpui/latest/gpui/struct.SharedUri.html)A [`SharedString`](https://docs.rs/gpui/latest/gpui/struct.SharedString.html) containing a URI.[Size](https://docs.rs/gpui/latest/gpui/struct.Size.html)A structure representing a two-dimensional size with width and height in a given unit.[SizeRefinement](https://docs.rs/gpui/latest/gpui/struct.SizeRefinement.html)A refinable version of [`#ident`], see that documentation for details.[SourceMetadata](https://docs.rs/gpui/latest/gpui/struct.SourceMetadata.html)Metadata for a given [ScreenCaptureSource](https://docs.rs/gpui/latest/gpui/trait.ScreenCaptureSource.html)[Stateful](https://docs.rs/gpui/latest/gpui/struct.Stateful.html)A wrapper around an element that can store state, produced after assigning an ElementId.[StrikethroughStyle](https://docs.rs/gpui/latest/gpui/struct.StrikethroughStyle.html)The properties that can be applied to a strikethrough.[StrikethroughStyleRefinement](https://docs.rs/gpui/latest/gpui/struct.StrikethroughStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[StrokeOptions](https://docs.rs/gpui/latest/gpui/struct.StrokeOptions.html)Parameters for the tessellator.[Style](https://docs.rs/gpui/latest/gpui/struct.Style.html)The CSS styling that can be applied to an element via the `Styled` trait[StyleRefinement](https://docs.rs/gpui/latest/gpui/struct.StyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[StyledText](https://docs.rs/gpui/latest/gpui/struct.StyledText.html)Renders text with runs of different styles.[Subscription](https://docs.rs/gpui/latest/gpui/struct.Subscription.html)A handle to a subscription created by GPUI. When dropped, the subscription
is cancelled and the callback will no longer be invoked.[Surface](https://docs.rs/gpui/latest/gpui/struct.Surface.html)A surface element.[Svg](https://docs.rs/gpui/latest/gpui/struct.Svg.html)An SVG element.[SystemWindowTabController](https://docs.rs/gpui/latest/gpui/struct.SystemWindowTabController.html)A controller for managing window tabs.[Task](https://docs.rs/gpui/latest/gpui/struct.Task.html)Task is a primitive that allows work to happen in the background.[TaskLabel](https://docs.rs/gpui/latest/gpui/struct.TaskLabel.html)A task label is an opaque identifier that you can use to
refer to a task in tests.[TextLayout](https://docs.rs/gpui/latest/gpui/struct.TextLayout.html)The Layout for TextElement. This can be used to map indices to pixels and vice versa.[TextRun](https://docs.rs/gpui/latest/gpui/struct.TextRun.html)A styled run of text, for use in [`crate::TextLayout`](https://docs.rs/gpui/latest/gpui/struct.TextLayout.html).[TextStyle](https://docs.rs/gpui/latest/gpui/struct.TextStyle.html)The properties that can be used to style text in GPUI[TextStyleRefinement](https://docs.rs/gpui/latest/gpui/struct.TextStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[TextSystem](https://docs.rs/gpui/latest/gpui/struct.TextSystem.html)The GPUI text rendering sub system.[Tiling](https://docs.rs/gpui/latest/gpui/struct.Tiling.html)A type to describe which sides of the window are currently tiled in some way[Timeout](https://docs.rs/gpui/latest/gpui/struct.Timeout.html)Error returned by with\_timeout when the timeout duration elapsed before the future resolved[Timer](https://docs.rs/gpui/latest/gpui/struct.Timer.html)A future or stream that emits timed events.[TitlebarOptions](https://docs.rs/gpui/latest/gpui/struct.TitlebarOptions.html)The options that can be configured for a window’s titlebar[TooltipId](https://docs.rs/gpui/latest/gpui/struct.TooltipId.html)An identifier for a tooltip.[Transformation](https://docs.rs/gpui/latest/gpui/struct.Transformation.html)A transformation to apply to an SVG element.[TransformationMatrix](https://docs.rs/gpui/latest/gpui/struct.TransformationMatrix.html)A data type representing a 2 dimensional transformation that can be applied to an element.[UTF16Selection](https://docs.rs/gpui/latest/gpui/struct.UTF16Selection.html)A struct representing a selection in a text buffer, in UTF16 characters.
This is different from a range because the head may be before the tail.[UnderlineStyle](https://docs.rs/gpui/latest/gpui/struct.UnderlineStyle.html)The properties that can be applied to an underline.[UnderlineStyleRefinement](https://docs.rs/gpui/latest/gpui/struct.UnderlineStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[UniformList](https://docs.rs/gpui/latest/gpui/struct.UniformList.html)A list element for efficiently laying out and displaying a list of uniform-height elements.[UniformListFrameState](https://docs.rs/gpui/latest/gpui/struct.UniformListFrameState.html)Frame state used by the [UniformList](https://docs.rs/gpui/latest/gpui/struct.UniformList.html).[UniformListScrollHandle](https://docs.rs/gpui/latest/gpui/struct.UniformListScrollHandle.html)A handle for controlling the scroll position of a uniform list.
This should be stored in your view and passed to the uniform\_list on each frame.[UniformListScrollState](https://docs.rs/gpui/latest/gpui/struct.UniformListScrollState.html)[WeakEntity](https://docs.rs/gpui/latest/gpui/struct.WeakEntity.html)A weak reference to a entity of the given type.[WeakFocusHandle](https://docs.rs/gpui/latest/gpui/struct.WeakFocusHandle.html)A weak reference to a focus handle.[Window](https://docs.rs/gpui/latest/gpui/struct.Window.html)Holds the state for a specific window.[WindowControls](https://docs.rs/gpui/latest/gpui/struct.WindowControls.html)What window controls this platform supports[WindowHandle](https://docs.rs/gpui/latest/gpui/struct.WindowHandle.html)A handle to a window with a specific root view type.
Note that this does not keep the window alive on its own.[WindowId](https://docs.rs/gpui/latest/gpui/struct.WindowId.html)A unique identifier for a window.[WindowOptions](https://docs.rs/gpui/latest/gpui/struct.WindowOptions.html)The variables that can be configured when creating a new window[WindowTextSystem](https://docs.rs/gpui/latest/gpui/struct.WindowTextSystem.html)The GPUI text layout subsystem.[WrapBoundary](https://docs.rs/gpui/latest/gpui/struct.WrapBoundary.html)A boundary at which a line was wrapped[WrappedLine](https://docs.rs/gpui/latest/gpui/struct.WrappedLine.html)A line of text that has been shaped, decorated, and wrapped by the text layout system.[WrappedLineLayout](https://docs.rs/gpui/latest/gpui/struct.WrappedLineLayout.html)A line of text that has been wrapped to fit a given width[AbsoluteLength](https://docs.rs/gpui/latest/gpui/enum.AbsoluteLength.html)Represents an absolute length in pixels or rems.[ActionBuildError](https://docs.rs/gpui/latest/gpui/enum.ActionBuildError.html)Error type for `Keystroke::parse`. This is used instead of `anyhow::Error` so that Zed can use
markdown to display it.[AlignContent](https://docs.rs/gpui/latest/gpui/enum.AlignContent.html)Sets the distribution of space between and around content items
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[AlignItems](https://docs.rs/gpui/latest/gpui/enum.AlignItems.html)Used to control how child nodes are aligned.
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[AnchoredFitMode](https://docs.rs/gpui/latest/gpui/enum.AnchoredFitMode.html)Which algorithm to use when fitting the anchored element to be inside the window.[AnchoredPositionMode](https://docs.rs/gpui/latest/gpui/enum.AnchoredPositionMode.html)Which algorithm to use when positioning the anchored element.[ArcCow](https://docs.rs/gpui/latest/gpui/enum.ArcCow.html)[AssetLogger](https://docs.rs/gpui/latest/gpui/enum.AssetLogger.html)An asset Loader which logs the [`Err`](https://doc.rust-lang.org/nightly/core/result/enum.Result.html#variant.Err) variant of a [`Result`](https://doc.rust-lang.org/nightly/core/result/enum.Result.html) during loading[AvailableSpace](https://docs.rs/gpui/latest/gpui/enum.AvailableSpace.html)The space available for an element to be laid out in[Axis](https://docs.rs/gpui/latest/gpui/enum.Axis.html)Axis in a 2D cartesian space.[BorderStyle](https://docs.rs/gpui/latest/gpui/enum.BorderStyle.html)The style of a border.[ClickEvent](https://docs.rs/gpui/latest/gpui/enum.ClickEvent.html)A click event, generated when a mouse button or keyboard button is pressed and released.[ClipboardEntry](https://docs.rs/gpui/latest/gpui/enum.ClipboardEntry.html)Either a ClipboardString or a ClipboardImage[ColorSpace](https://docs.rs/gpui/latest/gpui/enum.ColorSpace.html)A color space for color interpolation.[Corner](https://docs.rs/gpui/latest/gpui/enum.Corner.html)Identifies a corner of a 2d box.[CursorStyle](https://docs.rs/gpui/latest/gpui/enum.CursorStyle.html)The style of the cursor (pointer)[Decorations](https://docs.rs/gpui/latest/gpui/enum.Decorations.html)A type to describe how this window is currently configured[DefiniteLength](https://docs.rs/gpui/latest/gpui/enum.DefiniteLength.html)A non-auto length that can be defined in pixels, rems, or percent of parent.[DispatchPhase](https://docs.rs/gpui/latest/gpui/enum.DispatchPhase.html)Represents the two different phases when dispatching events.[Display](https://docs.rs/gpui/latest/gpui/enum.Display.html)Sets the layout used for the children of this node[ElementId](https://docs.rs/gpui/latest/gpui/enum.ElementId.html)An identifier for an [`Element`](https://docs.rs/gpui/latest/gpui/trait.Element.html).[FileDropEvent](https://docs.rs/gpui/latest/gpui/enum.FileDropEvent.html)A file drop event from the platform, generated when files are dragged and dropped onto the window.[Fill](https://docs.rs/gpui/latest/gpui/enum.Fill.html)The kinds of fill that can be applied to a shape.[FillRule](https://docs.rs/gpui/latest/gpui/enum.FillRule.html)The fill rule defines how to determine what is inside and what is outside of the shape.[FlexDirection](https://docs.rs/gpui/latest/gpui/enum.FlexDirection.html)The direction of the flexbox layout main axis.[FlexWrap](https://docs.rs/gpui/latest/gpui/enum.FlexWrap.html)Controls whether flex items are forced onto one line or can wrap onto multiple lines.[FontStyle](https://docs.rs/gpui/latest/gpui/enum.FontStyle.html)Allows italic or oblique faces to be selected.[GridPlacement](https://docs.rs/gpui/latest/gpui/enum.GridPlacement.html)The placement of an item within a grid layout’s column or row.[HitboxBehavior](https://docs.rs/gpui/latest/gpui/enum.HitboxBehavior.html)How the hitbox affects mouse behavior.[ImageAssetLoader](https://docs.rs/gpui/latest/gpui/enum.ImageAssetLoader.html)An image loader for the GPUI asset system[ImageCacheError](https://docs.rs/gpui/latest/gpui/enum.ImageCacheError.html)An error that can occur when interacting with the image cache.[ImageCacheItem](https://docs.rs/gpui/latest/gpui/enum.ImageCacheItem.html)An image cache item[ImageFormat](https://docs.rs/gpui/latest/gpui/enum.ImageFormat.html)One of the editor’s supported image formats (e.g. PNG, JPEG) - used when dealing with images in the clipboard[ImageSource](https://docs.rs/gpui/latest/gpui/enum.ImageSource.html)A source of image content.[KeyBindingContextPredicate](https://docs.rs/gpui/latest/gpui/enum.KeyBindingContextPredicate.html)A datastructure for resolving whether an action should be dispatched
Representing a small language for describing which contexts correspond
to which actions.[KeyboardButton](https://docs.rs/gpui/latest/gpui/enum.KeyboardButton.html)An enum representing the keyboard button that was pressed for a click event.[Length](https://docs.rs/gpui/latest/gpui/enum.Length.html)A length that can be defined in pixels, rems, percent of parent, or auto.[LineFragment](https://docs.rs/gpui/latest/gpui/enum.LineFragment.html)A fragment of a line that can be wrapped.[ListAlignment](https://docs.rs/gpui/latest/gpui/enum.ListAlignment.html)Whether the list is scrolling from top to bottom or bottom to top.[ListHorizontalSizingBehavior](https://docs.rs/gpui/latest/gpui/enum.ListHorizontalSizingBehavior.html)The horizontal sizing behavior to apply during layout.[ListMeasuringBehavior](https://docs.rs/gpui/latest/gpui/enum.ListMeasuringBehavior.html)The measuring behavior to apply during layout.[ListSizingBehavior](https://docs.rs/gpui/latest/gpui/enum.ListSizingBehavior.html)The sizing behavior to apply during layout.[MenuItem](https://docs.rs/gpui/latest/gpui/enum.MenuItem.html)The different kinds of items that can be in a menu[MouseButton](https://docs.rs/gpui/latest/gpui/enum.MouseButton.html)An enum representing the mouse button that was pressed.[NavigationDirection](https://docs.rs/gpui/latest/gpui/enum.NavigationDirection.html)A navigation direction, such as back or forward.[ObjectFit](https://docs.rs/gpui/latest/gpui/enum.ObjectFit.html)How to fit the image into the bounds of the element.[OsAction](https://docs.rs/gpui/latest/gpui/enum.OsAction.html)OS actions are actions that are recognized by the operating system
This allows the operating system to provide specialized behavior for
these actions[Overflow](https://docs.rs/gpui/latest/gpui/enum.Overflow.html)How children overflowing their container should affect layout[OwnedMenuItem](https://docs.rs/gpui/latest/gpui/enum.OwnedMenuItem.html)The different kinds of items that can be in a menu[PathStyle](https://docs.rs/gpui/latest/gpui/enum.PathStyle.html)Style of the PathBuilder[PlatformInput](https://docs.rs/gpui/latest/gpui/enum.PlatformInput.html)An enum corresponding to all kinds of platform input events.[Position](https://docs.rs/gpui/latest/gpui/enum.Position.html)The positioning strategy for this item.[PromptButton](https://docs.rs/gpui/latest/gpui/enum.PromptButton.html)Prompt Button[PromptLevel](https://docs.rs/gpui/latest/gpui/enum.PromptLevel.html)What kind of prompt styling to show[ResizeEdge](https://docs.rs/gpui/latest/gpui/enum.ResizeEdge.html)Which part of the window to resize[Resource](https://docs.rs/gpui/latest/gpui/enum.Resource.html)An enum representing[ScrollDelta](https://docs.rs/gpui/latest/gpui/enum.ScrollDelta.html)The scroll delta for a scroll wheel event.[ScrollStrategy](https://docs.rs/gpui/latest/gpui/enum.ScrollStrategy.html)Where to place the element scrolled to.[SurfaceSource](https://docs.rs/gpui/latest/gpui/enum.SurfaceSource.html)A source of a surface’s content.[SystemMenuType](https://docs.rs/gpui/latest/gpui/enum.SystemMenuType.html)The type of system menu[TextAlign](https://docs.rs/gpui/latest/gpui/enum.TextAlign.html)How to align text within the element[TextOverflow](https://docs.rs/gpui/latest/gpui/enum.TextOverflow.html)How to truncate text that overflows the width of the element[TouchPhase](https://docs.rs/gpui/latest/gpui/enum.TouchPhase.html)The phase of a touch motion event.
Based on the winit enum of the same name.[Visibility](https://docs.rs/gpui/latest/gpui/enum.Visibility.html)The value of the visibility property, similar to the CSS property `visibility`[WhiteSpace](https://docs.rs/gpui/latest/gpui/enum.WhiteSpace.html)How to handle whitespace in text[WindowAppearance](https://docs.rs/gpui/latest/gpui/enum.WindowAppearance.html)The appearance of the window, as defined by the operating system.[WindowBackgroundAppearance](https://docs.rs/gpui/latest/gpui/enum.WindowBackgroundAppearance.html)The appearance of the background of the window itself, when there is
no content or the content is transparent.[WindowBounds](https://docs.rs/gpui/latest/gpui/enum.WindowBounds.html)Represents the status of how a window should be opened.[WindowControlArea](https://docs.rs/gpui/latest/gpui/enum.WindowControlArea.html)A type of window control area that corresponds to the platform window.[WindowDecorations](https://docs.rs/gpui/latest/gpui/enum.WindowDecorations.html)A type to describe the appearance of a window[WindowKind](https://docs.rs/gpui/latest/gpui/enum.WindowKind.html)The kind of window to create[KEYSTROKE\_PARSE\_EXPECTED\_MESSAGE](https://docs.rs/gpui/latest/gpui/constant.KEYSTROKE_PARSE_EXPECTED_MESSAGE.html)Sentence explaining what keystroke parser expects, starting with “Expected …”[LOADING\_DELAY](https://docs.rs/gpui/latest/gpui/constant.LOADING_DELAY.html)The delay before showing the loading state.[SHUTDOWN\_TIMEOUT](https://docs.rs/gpui/latest/gpui/constant.SHUTDOWN_TIMEOUT.html)The duration for which futures returned from [Context::on\_app\_quit](https://docs.rs/gpui/latest/gpui/struct.Context.html#method.on_app_quit) can run before the application fully quits.[Action](https://docs.rs/gpui/latest/gpui/trait.Action.html)Actions are used to implement keyboard-driven UI. When you declare an action, you can bind keys
to the action in the keymap and listeners for that action in the element tree.[Along](https://docs.rs/gpui/latest/gpui/trait.Along.html)A trait for accessing the given unit along a certain axis.[AnimationExt](https://docs.rs/gpui/latest/gpui/trait.AnimationExt.html)An extension trait for adding the animation wrapper to both Elements and Components[AppContext](https://docs.rs/gpui/latest/gpui/trait.AppContext.html)The context trait, allows the different contexts in GPUI to be used
interchangeably for certain operations.[AsKeystroke](https://docs.rs/gpui/latest/gpui/trait.AsKeystroke.html)This is a helper trait so that we can simplify the implementation of some functions[Asset](https://docs.rs/gpui/latest/gpui/trait.Asset.html)A trait for asynchronous asset loading.[AssetSource](https://docs.rs/gpui/latest/gpui/trait.AssetSource.html)A source of assets for this app to use.[BorrowAppContext](https://docs.rs/gpui/latest/gpui/trait.BorrowAppContext.html)A helper trait for auto-implementing certain methods on contexts that
can be used interchangeably.[Element](https://docs.rs/gpui/latest/gpui/trait.Element.html)Implemented by types that participate in laying out and painting the contents of a window.
Elements form a tree and are laid out according to web-based layout rules, as implemented by Taffy.
You can create custom elements by implementing this trait, see the module-level documentation
for more details.[EntityInputHandler](https://docs.rs/gpui/latest/gpui/trait.EntityInputHandler.html)Implement this trait to allow views to handle textual input when implementing an editor, field, etc.[EventEmitter](https://docs.rs/gpui/latest/gpui/trait.EventEmitter.html)A trait for tying together the types of a GPUI entity and the events it can
emit.[Flatten](https://docs.rs/gpui/latest/gpui/trait.Flatten.html)A flatten equivalent for anyhow `Result`s.[Focusable](https://docs.rs/gpui/latest/gpui/trait.Focusable.html)Focusable allows users of your view to easily
focus it (using window.focus\_view(cx, view))[FutureExt](https://docs.rs/gpui/latest/gpui/trait.FutureExt.html)Extensions for Future types that provide additional combinators and utilities.[Global](https://docs.rs/gpui/latest/gpui/trait.Global.html)A marker trait for types that can be stored in GPUI’s global state.[Half](https://docs.rs/gpui/latest/gpui/trait.Half.html)Provides a trait for types that can calculate half of their value.[ImageCache](https://docs.rs/gpui/latest/gpui/trait.ImageCache.html)An object that can handle the caching and unloading of images.
Implementations of this trait should ensure that images are removed from all windows when they are no longer needed.[ImageCacheProvider](https://docs.rs/gpui/latest/gpui/trait.ImageCacheProvider.html)An object that can create an ImageCache during the render phase.
See the ImageCache trait for more information.[InputEvent](https://docs.rs/gpui/latest/gpui/trait.InputEvent.html)An event from a platform input source.[InputHandler](https://docs.rs/gpui/latest/gpui/trait.InputHandler.html)Zed’s interface for handling text input from the platform’s IME system
This is currently a 1:1 exposure of the NSTextInputClient API:[InteractiveElement](https://docs.rs/gpui/latest/gpui/trait.InteractiveElement.html)A trait for elements that want to use the standard GPUI event handlers that don’t
require any state.[IntoElement](https://docs.rs/gpui/latest/gpui/trait.IntoElement.html)Implemented by any type that can be converted into an element.[IsEmpty](https://docs.rs/gpui/latest/gpui/trait.IsEmpty.html)[IsZero](https://docs.rs/gpui/latest/gpui/trait.IsZero.html)A trait for checking if a value is zero.[KeyEvent](https://docs.rs/gpui/latest/gpui/trait.KeyEvent.html)A key event from the platform.[ManagedView](https://docs.rs/gpui/latest/gpui/trait.ManagedView.html)ManagedView is a view (like a Modal, Popover, Menu, etc.)
where the lifecycle of the view is handled by another view.[MouseEvent](https://docs.rs/gpui/latest/gpui/trait.MouseEvent.html)A mouse event from the platform.[Negate](https://docs.rs/gpui/latest/gpui/trait.Negate.html)Provides a trait for types that can negate their values.[ParentElement](https://docs.rs/gpui/latest/gpui/trait.ParentElement.html)This is a helper trait to provide a uniform interface for constructing elements that
can accept any number of any kind of child elements[PlatformDisplay](https://docs.rs/gpui/latest/gpui/trait.PlatformDisplay.html)A handle to a platform’s display, e.g. a monitor or laptop screen.[PlatformKeyboardLayout](https://docs.rs/gpui/latest/gpui/trait.PlatformKeyboardLayout.html)A trait for platform-specific keyboard layouts[PlatformKeyboardMapper](https://docs.rs/gpui/latest/gpui/trait.PlatformKeyboardMapper.html)A trait for platform-specific keyboard mappings[Prompt](https://docs.rs/gpui/latest/gpui/trait.Prompt.html)A prompt that can be rendered in the window.[ReadGlobal](https://docs.rs/gpui/latest/gpui/trait.ReadGlobal.html)A trait for reading a global value from the context.[Refineable](https://docs.rs/gpui/latest/gpui/trait.Refineable.html)A trait for types that can be refined with partial updates.[Render](https://docs.rs/gpui/latest/gpui/trait.Render.html)An object that can be drawn to the screen. This is the trait that distinguishes “views” from
other entities. Views are `Entity`’s which `impl Render` and drawn to the screen.[RenderOnce](https://docs.rs/gpui/latest/gpui/trait.RenderOnce.html)You can derive [`IntoElement`](https://docs.rs/gpui/latest/gpui/trait.IntoElement.html) on any type that implements this trait.
It is used to construct reusable `components` out of plain data. Think of
components as a recipe for a certain pattern of elements. RenderOnce allows
you to invoke this pattern, without breaking the fluent builder pattern of
the element APIs.[ScreenCaptureSource](https://docs.rs/gpui/latest/gpui/trait.ScreenCaptureSource.html)A source of on-screen video content that can be captured.[ScreenCaptureStream](https://docs.rs/gpui/latest/gpui/trait.ScreenCaptureStream.html)A video stream captured from a screen.[StatefulInteractiveElement](https://docs.rs/gpui/latest/gpui/trait.StatefulInteractiveElement.html)A trait for elements that want to use the standard GPUI interactivity features
that require state.[Styled](https://docs.rs/gpui/latest/gpui/trait.Styled.html)A trait for elements that can be styled.
Use this to opt-in to a utility CSS-like styling API.[StyledImage](https://docs.rs/gpui/latest/gpui/trait.StyledImage.html)Style an image element.[UniformListDecoration](https://docs.rs/gpui/latest/gpui/trait.UniformListDecoration.html)A decoration for a [`UniformList`](https://docs.rs/gpui/latest/gpui/struct.UniformList.html). This can be used for various things,
such as rendering indent guides, or other visual effects.[UpdateGlobal](https://docs.rs/gpui/latest/gpui/trait.UpdateGlobal.html)A trait for updating a global value in the context.[VisualContext](https://docs.rs/gpui/latest/gpui/trait.VisualContext.html)This trait is used for the different visual contexts in GPUI that
require a window to be present.[anchored](https://docs.rs/gpui/latest/gpui/fn.anchored.html)anchored gives you an element that will avoid overflowing the window bounds.
Its children should have no margin to avoid measurement issues.[auto](https://docs.rs/gpui/latest/gpui/fn.auto.html)Returns a `Length` representing an automatic length.[background\_executor](https://docs.rs/gpui/latest/gpui/fn.background_executor.html)Returns a background executor for the current platform.[black](https://docs.rs/gpui/latest/gpui/fn.black.html)Pure black in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[blue](https://docs.rs/gpui/latest/gpui/fn.blue.html)The color blue in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[bounce](https://docs.rs/gpui/latest/gpui/fn.bounce.html)Apply the given easing function, first in the forward direction and then in the reverse direction[bounds](https://docs.rs/gpui/latest/gpui/fn.bounds.html)Create a bounds with the given origin and size[canvas](https://docs.rs/gpui/latest/gpui/fn.canvas.html)Construct a canvas element with the given paint callback.
Useful for adding short term custom drawing to a view.[combine\_highlights](https://docs.rs/gpui/latest/gpui/fn.combine_highlights.html)Combine and merge the highlights and ranges in the two iterators.[deferred](https://docs.rs/gpui/latest/gpui/fn.deferred.html)Builds a `Deferred` element, which delays the layout and paint of its child.[div](https://docs.rs/gpui/latest/gpui/fn.div.html)Construct a new [`Div`](https://docs.rs/gpui/latest/gpui/struct.Div.html) element[ease\_in\_out](https://docs.rs/gpui/latest/gpui/fn.ease_in_out.html)The quadratic ease-in-out function, which starts and ends slowly but speeds up in the middle[ease\_out\_quint](https://docs.rs/gpui/latest/gpui/fn.ease_out_quint.html)The Quint ease-out function, which starts quickly and decelerates to a stop[fallback\_prompt\_renderer](https://docs.rs/gpui/latest/gpui/fn.fallback_prompt_renderer.html)Use this function in conjunction with [App::set\_prompt\_builder](https://docs.rs/gpui/latest/gpui/struct.App.html#method.set_prompt_builder) to force
GPUI to always use the fallback prompt renderer.[fill](https://docs.rs/gpui/latest/gpui/fn.fill.html)Creates a filled quad with the given bounds and background color.[font](https://docs.rs/gpui/latest/gpui/fn.font.html)Get a [`Font`](https://docs.rs/gpui/latest/gpui/struct.Font.html) for a given name.[generate\_list\_of\_all\_registered\_actions](https://docs.rs/gpui/latest/gpui/fn.generate_list_of_all_registered_actions.html)Generate a list of all the registered actions.
Useful for transforming the list of available actions into a
format suited for static analysis such as in validating keymaps, or
generating documentation.[green](https://docs.rs/gpui/latest/gpui/fn.green.html)The color green in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[guess\_compositor](https://docs.rs/gpui/latest/gpui/fn.guess_compositor.html)Return which compositor we’re guessing we’ll use.
Does not attempt to connect to the given compositor[hash](https://docs.rs/gpui/latest/gpui/fn.hash.html)Use a quick, non-cryptographically secure hash function to get an identifier from data[hsla](https://docs.rs/gpui/latest/gpui/fn.hsla.html)Construct an [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html) object from plain values[image\_cache](https://docs.rs/gpui/latest/gpui/fn.image_cache.html)An image cache element, all its child img elements will use the cache specified by this element.
Note that this could as simple as passing an `Entity\<T: ImageCache\>`[img](https://docs.rs/gpui/latest/gpui/fn.img.html)Create a new image element.[is\_no\_action](https://docs.rs/gpui/latest/gpui/fn.is_no_action.html)Returns whether or not this action represents a removed key binding.[linear](https://docs.rs/gpui/latest/gpui/fn.linear.html)The linear easing function, or delta itself[linear\_color\_stop](https://docs.rs/gpui/latest/gpui/fn.linear_color_stop.html)Creates a new linear color stop.[linear\_gradient](https://docs.rs/gpui/latest/gpui/fn.linear_gradient.html)Creates a LinearGradient background color.[list](https://docs.rs/gpui/latest/gpui/fn.list.html)Construct a new list element[opaque\_grey](https://docs.rs/gpui/latest/gpui/fn.opaque_grey.html)Opaque grey in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html), values will be clamped to the range [0, 1][outline](https://docs.rs/gpui/latest/gpui/fn.outline.html)Creates a rectangle outline with the given bounds, border color, and a 1px border width[pattern\_slash](https://docs.rs/gpui/latest/gpui/fn.pattern_slash.html)Creates a hash pattern background[percentage](https://docs.rs/gpui/latest/gpui/fn.percentage.html)Generate a `Radian` from a percentage of a full circle.[phi](https://docs.rs/gpui/latest/gpui/fn.phi.html)Returns the Golden Ratio, i.e. `\~(1.0 + sqrt(5.0)) / 2.0`.[point](https://docs.rs/gpui/latest/gpui/fn.point.html)Constructs a new `Point\<T\>` with the given x and y coordinates.[pulsating\_between](https://docs.rs/gpui/latest/gpui/fn.pulsating_between.html)A custom easing function for pulsating alpha that slows down as it approaches 0.1[px](https://docs.rs/gpui/latest/gpui/fn.px.html)Constructs a `Pixels` value representing a length in pixels.[quad](https://docs.rs/gpui/latest/gpui/fn.quad.html)Creates a quad with the given parameters.[quadratic](https://docs.rs/gpui/latest/gpui/fn.quadratic.html)The quadratic easing function, delta \* delta[radians](https://docs.rs/gpui/latest/gpui/fn.radians.html)Create a `Radian` from a raw value[red](https://docs.rs/gpui/latest/gpui/fn.red.html)The color red in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[relative](https://docs.rs/gpui/latest/gpui/fn.relative.html)Constructs a `DefiniteLength` representing a relative fraction of a parent size.[rems](https://docs.rs/gpui/latest/gpui/fn.rems.html)Constructs a `Rems` value representing a length in rems.[retain\_all](https://docs.rs/gpui/latest/gpui/fn.retain_all.html)Constructs a retain-all image cache that uses the element state associated with the given ID.[rgb](https://docs.rs/gpui/latest/gpui/fn.rgb.html)Convert an RGB hex color code number to a color type[rgba](https://docs.rs/gpui/latest/gpui/fn.rgba.html)Convert an RGBA hex color code number to [`Rgba`](https://docs.rs/gpui/latest/gpui/struct.Rgba.html)[size](https://docs.rs/gpui/latest/gpui/fn.size.html)Constructs a new `Size\<T\>` with the provided width and height.[solid\_background](https://docs.rs/gpui/latest/gpui/fn.solid_background.html)Creates a solid background color.[surface](https://docs.rs/gpui/latest/gpui/fn.surface.html)Create a new surface element.[svg](https://docs.rs/gpui/latest/gpui/fn.svg.html)Create a new SVG element.[transparent\_black](https://docs.rs/gpui/latest/gpui/fn.transparent_black.html)Transparent black in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[transparent\_white](https://docs.rs/gpui/latest/gpui/fn.transparent_white.html)Transparent white in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[uniform\_list](https://docs.rs/gpui/latest/gpui/fn.uniform_list.html)uniform\_list provides lazy rendering for a set of items that are of uniform height.
When rendered into a container with overflow-y: hidden and a fixed (or max) height,
uniform\_list will only render the visible subset of items.[white](https://docs.rs/gpui/latest/gpui/fn.white.html)Pure white in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[yellow](https://docs.rs/gpui/latest/gpui/fn.yellow.html)The color yellow in [`Hsla`](https://docs.rs/gpui/latest/gpui/struct.Hsla.html)[AlignSelf](https://docs.rs/gpui/latest/gpui/type.AlignSelf.html)Used to control how the specified nodes is aligned.
Overrides the parent Node’s `AlignItems` property.
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[ImageLoadingTask](https://docs.rs/gpui/latest/gpui/type.ImageLoadingTask.html)An image loading task associated with an image cache.[ImgResourceLoader](https://docs.rs/gpui/latest/gpui/type.ImgResourceLoader.html)A type alias to the resource loader that the `img()` element uses.[InspectorRenderer](https://docs.rs/gpui/latest/gpui/type.InspectorRenderer.html)Function set on `App` to render the inspector UI.[JustifyContent](https://docs.rs/gpui/latest/gpui/type.JustifyContent.html)Sets the distribution of space between and around content items
For Flexbox it controls alignment in the main axis
For Grid it controls alignment in the inline axis[JustifyItems](https://docs.rs/gpui/latest/gpui/type.JustifyItems.html)Used to control how child nodes are aligned.
Does not apply to Flexbox, and will be ignored if specified on a flex container
For Grid it controls alignment in the inline axis[JustifySelf](https://docs.rs/gpui/latest/gpui/type.JustifySelf.html)Used to control how the specified nodes is aligned.
Overrides the parent Node’s `JustifyItems` property.
Does not apply to Flexbox, and will be ignored if specified on a flex child
For Grid it controls alignment in the inline axis[Result](https://docs.rs/gpui/latest/gpui/type.Result.html)`Result\<T, Error\>`[Transform](https://docs.rs/gpui/latest/gpui/type.Transform.html)Alias for `euclid::default::Transform2D\<f32\>`[ctor](https://docs.rs/gpui/latest/gpui/attr.ctor.html)[test](https://docs.rs/gpui/latest/gpui/attr.test.html)`#[gpui::test]` can be used to annotate test functions that run with GPUI support.[Action](https://docs.rs/gpui/latest/gpui/derive.Action.html)`Action` derive macro - see the trait documentation for details.[AppContext](https://docs.rs/gpui/latest/gpui/derive.AppContext.html)#[derive(AppContext)] is used to create a context out of anything that holds a `&mut App`
Note that a `#[app]` attribute is required to identify the variable holding the &mut App.[IntoElement](https://docs.rs/gpui/latest/gpui/derive.IntoElement.html)#[derive(IntoElement)] is used to create a Component out of anything that implements
the `RenderOnce` trait.[Refineable](https://docs.rs/gpui/latest/gpui/derive.Refineable.html)[VisualContext](https://docs.rs/gpui/latest/gpui/derive.VisualContext.html)#[derive(VisualContext)] is used to create a visual context out of anything that holds a `&mut Window` and
implements `AppContext`
Note that a `#[app]` and a `#[window]` attribute are required to identify the variables holding the &mut App,
and &mut Window respectively.

<a id="p2"></a>
## ↳ Docs.rs
<https://docs.rs/>

[
awa-0.6.4
Postgres-native background job queue — transactional enqueue, heartbeat crash recovery, SKIP LOCKED dispatch
one minute ago
](https://docs.rs/awa/0.6.4/awa/)

<a id="p3"></a>
### ↳ About Docs.rs
<https://docs.rs/about>

Docs.rs is an
[open source](https://github.com/rust-lang/docs.rs)
documentation host for crates of the
[Rust Programming Language](https://www.rust-lang.org/).
All libraries published to [crates.io](https://crates.io/)
are documented. If you just published a crate, your crate is likely
still in [the queue](#p10).
The source code of Docs.rs is available on
[GitHub](https://github.com/rust-lang/docs.rs). If
you ever encounter an issue, don't hesitate to report it! (And
thanks in advance!)
## [More about Docs.rs](#more-about-docsrs)
1. [Badges](#p4): How to use badges generated by Docs.rs
2. [Builds](#p5): How Docs.rs builds documentation for a crate
3. [Metadata](#p6): How you can configure a build
4. [Redirections](#p7): How Docs.rs uses semantic versioning in URLs
### [Version](#version)
Currently running Docs.rs version is: **0.0.0 (f1b150f0cd76f7cabcd39e1f4790ba771b28b5c4 2026-07-19 )**
### [Builds](#builds)
Summaries of the documentation build processes [are available at /releases/](https://docs.rs/releases).
### [JavaScript](#javascript)
JavaScript in support of documentation is allowed but not guaranteed to work on docs.rs. What that
means: If you write documentation that inlines some JavaScript (like
[KaTeX](https://katex.org/)), that's allowed, and
will probably work today but may break in the future.
However, it's not allowed to put JavaScript or other content in docs
published on docs.rs for the purpose of tracking visitors. For instance, adding Google Analytics
scripts, tracking pixels, or site verification for services like Google Search Console. Crates
that do this will have the relevant versions removed and may be blocked from docs.rs.
### [Contact](#contact)
Docs.rs is run and maintained by the [Docs.rs team](https://www.rust-lang.org/governance/teams/dev-tools#team-docs-rs).
You can find us in #t-docs-rs on [Zulip](https://rust-lang.zulipchat.com/#narrow/stream/356853-t-docs-rs).

<a id="p4"></a>
### ↳ Badges
<https://docs.rs/about/badges>

[
Docs.rs
](#p2)
* [docs.rs](#)
* [ About docs.rs](#p3)
* [ Badges](#p4)
* [ Builds](#p5)
* [ Metadata](#p6)
* [ Shorthand URLs](#p7)
* [ Download](#p8)
* [ Rustdoc JSON](#p9)
* [ Build queue](#p10)
* [ Privacy policy](https://foundation.rust-lang.org/policies/privacy-policy/#docs.rs)
* [Rust](#)
* [Rust website](https://www.rust-lang.org/)
* [The Book](https://doc.rust-lang.org/book/)
* [Standard Library API Reference](https://doc.rust-lang.org/std/)
* [Rust by Example](https://doc.rust-lang.org/rust-by-example/)
* [The Cargo Guide](https://doc.rust-lang.org/cargo/guide/)
* [Clippy Documentation](https://doc.rust-lang.org/nightly/clippy)
Docs.rs no longer has its own badges. Consider using [shields.io](https://shields.io/) instead.

<a id="p5"></a>
### ↳ Builds
<https://docs.rs/about/builds>

Docs.rs automatically builds documentation for crates released on [crates.io](https://crates.io/).
It may take a while to build your crate, depending on how many crates are in [the queue](#p10).
All crates are built in a sandbox using the nightly release of the Rust compiler.
The current version in use is `rustc 1.99.0-nightly (d0babd8b6 2026-07-15)`.
### [Notes on using Docs.rs](#notes-on-docsrs)
#### [Setting a README](#setting-a-readme)
The README displayed on docs.rs follows Cargo’s `package.readme` rules.
If `readme` is not set, docs.rs will look for `README.md`, `README.txt`, or `README` in the crate root.
Set `readme = "path/to/file"` to use a custom file, `readme = true` to use `README.md`, or `readme = false` to disable the README.
#### [Detecting Docs.rs](#detecting-docsrs)
To recognize Docs.rs from your Rust code, you can test for the `docsrs` cfg, e.g.:
```
#[cfg(docsrs)]
mod documentation;
```
The `docsrs` cfg only applies to the final rustdoc invocation (i.e. the crate currently
being documented). It does not apply to dependencies (including workspace ones).
To recognize Docs.rs from `build.rs` files, you can test for the environment variable `DOCS\_RS`, e.g.:
```
if std::env::var("DOCS_RS").is_ok() {
     ... your code here ...
}
```
This approach can be helpful if you need dependencies for building the library, but not for building the documentation.
#### [Cross-compiling](#cross-compiling)
All targets other than `x86\_64-unknown-linux-gnu` are cross-compiled. For implementation reasons, this is unlikely to change for the foreseeable future.
You can configure how your crate is built by adding [package metadata](#p6) to your `Cargo.toml`, e.g.:
```
[package.metadata.docs.rs]
rustc-args = ["--cfg", "my_cfg"]
```
Here, the compiler arguments are set so that `#[cfg(my\_cfg)]` (not to be confused with `#[cfg(doc)]`) can be used for conditional compilation.
This approach is also useful for setting [cargo features](https://doc.rust-lang.org/cargo/reference/features.html).
#### [Testing documentation builds in CI](#testing-builds-ci)
When you start using docs.rs metadata or `#[cfg(docsrs)]` in your code, you might run into issues
where your code builds fine locally but fails on docs.rs.
To avoid this, you can add [`cargo docs-rs`](https://github.com/dtolnay/cargo-docs-rs) to
your test-suite.
While it doesn't perfectly replicate our build environment, it can catch many common issues.
#### [Testing documentation builds locally](#testing-builds-locally)
The Docs.rs [README](https://github.com/rust-lang/docs.rs/blob/master/README.md#build-subcommand) describes how to build
unpublished crate documentation locally using the same build environment as the Docs.rs build agent.
### [Diagnosing failed builds](#diagnosing-failed-builds)
#### [Missing dependencies](#missing-dependencies)
Missing dependencies are a common reason for failed builds.
Docs.rs dependencies are managed through
[crates-build-env](https://github.com/rust-lang/crates-build-env).
See [Forge](https://forge.rust-lang.org/docs-rs/add-dependencies.html) for how to add a dependency.
#### [Write attempt on read-only directories](#read-only-directories)
Most of the sandbox is a read-only file system, including the source directory of your crate and its dependencies.
If your `build.rs` generates files that are relevant for documentation, consider writing to the
[cargo output directory](https://doc.rust-lang.org/cargo/reference/environment-variables.html#environment-variables-cargo-sets-for-crates),
passed in the environment variable `OUT\_DIR`.
#### [Hitting resource limits](#hitting-resource-limits)
All the builds are executed inside a sandbox with limited resources. The current limits are:
|Available RAM|6.44 GB|
|Maximum rustdoc execution time|15m|
|Maximum size of a build log|102.4 kB|
|Network access|blocked|
|Maximum number of build targets|10|
If your build fails because it hit one of these limits, please
[open an issue](https://github.com/rust-lang/docs.rs/issues/new/choose)
to get them increased for your crate.
Since our build agent has finite resources, we have to consider each case individually. However, there are a few general policies:
* Network access will not be enabled for any crate.
* Any crate that requests a time extension will be limited to one target.
#### [Other failures and requesting rebuilds](#failures-and-rebuilds)
If your crate fails to build for a reason not listed here, you can rebuild it from [crates.io](https://crates.io/) website as you can see below:
![crates.io dropdown menu showing two items: yank and rebuild docs](https://docs.rs/-/static/trigger-rebuild.png)
Or you can [file an issue](https://github.com/rust-lang/docs.rs/issues) if you think it's a **docs.rs** issue.

<a id="p6"></a>
### ↳ Metadata
<https://docs.rs/about/metadata>

You can customize docs.rs builds by defining `[package.metadata.docs.rs]`
table in your crates' `Cargo.toml`.
The available configuration flags you can customize are:
```
[package]
name = "test"

[package.metadata.docs.rs]

# Features to pass to Cargo (default: [])
features = ["feature1", "feature2"]

# Whether to pass `--all-features` to Cargo (default: false)
all-features = true

# Whether to pass `--no-default-features` to Cargo (default: false)
no-default-features = true

# Target to test build on, used as the default landing page (default: "x86_64-unknown-linux-gnu")
#
# Any target supported by rustup can be used.
default-target = "x86_64-unknown-linux-gnu"

# Targets to build (default: see below)
#
# Any target supported by rustup can be used.
#
# Default targets:
# - x86_64-unknown-linux-gnu
# - aarch64-apple-darwin
# - x86_64-pc-windows-msvc
# - aarch64-unknown-linux-gnu
# - i686-pc-windows-msvc
#
# Set this to `[]` to only build the default target.
#
# If `default-target` is unset, the first element of `targets` is treated as the default target.
# Otherwise, these `targets` are built in addition to the default target.
# If both `default-target` and `targets` are unset,
#   all tier-one targets will be built and `x86_64-unknown-linux-gnu` will be used as the default target.
targets = ["aarch64-apple-darwin", "x86_64-pc-windows-msvc"]

# If you want to instead add another target without overwriting the default ones:
additional-targets = ["i686-apple-darwin"]

# Additional `RUSTFLAGS` to set (default: [])
rustc-args = ["--example-rustc-arg"]

# Additional `RUSTDOCFLAGS` to set (default: [])
rustdoc-args = ["--example-rustdoc-arg"]

# List of command line arguments for `cargo`.
#
# These cannot be a subcommand, they may only be options.
cargo-args = ["-Z", "build-std"]
```

<a id="p7"></a>
### ↳ Shorthand URLs
<https://docs.rs/about/redirections>

Docs.rs uses semver to parse URLs. You can use this feature to access
crates' documentation easily. Example of URL redirections for
`clap` crate:
|URL|Redirects to documentation of|
|[docs.rs/clap](https://docs.rs/clap)|Latest version of clap|
|[docs.rs/clap::Command](https://docs.rs/clap::Command)|Latest version of clap, and search for "Command" within the crate|
|[docs.rs/clap/\~2](https://docs.rs/clap/~2)|2.\* version|
|[docs.rs/clap/\~2.9](https://docs.rs/clap/~2.9)|2.9.\* version|
|[docs.rs/clap/2.9.3](https://docs.rs/clap/2.9.3)|
2.9.3 version (you don't need `=` unlike semver)
|
|[docs.rs/clap/\*](https://docs.rs/clap/*)|
Latest version of this page (if it still exists). "latest" or "newest" work as well as
`\*`.
|

<a id="p8"></a>
### ↳ Download
<https://docs.rs/about/download>

docs.rs stores the `rustdoc` output in a ZIP file.
These archives can be used as a base for further processing of
the documentation for offline readers like Dash or Zeal.
**They are not directly usable for offline documentation.**
## URLs
The download is possible for specific or semantic versions:
* [
docs.rs/crate/clap/4.0.4/download
](https://docs.rs/crate/clap/4.0.4/download)
* [
docs.rs/crate/clap/\~4/download
](https://docs.rs/crate/clap/~4/download)
But also via [
docs.rs/crate/clap/latest/download
](https://docs.rs/crate/clap/latest/download) to get the latest version.
## processing / caveats
To unpack the ZIP file you need any zip utility that supports
PKZIP version 4.6 and BZIP2 & Deflate compression.
The archives will contain all the documentation HTML files for all
targets and CSS/JS assets that are specific to the build. The default
target will be found at the root, and other targets each in its own
subfolder.
Docs.rs is running rustdoc with `--static-root-path "/-/rustdoc.static/"`,
which leads to all references to static assets breaking if they are not
available under that path. Older builds used `--static-root-path "/"`, which
means you will have to handle both.
Since we're also adding `--emit=invocation-specific` to our build
the archives will *not* contain any static assets that are specific to the
toolchain. For now these will have to be downloaded file-by-file directly
from docs.rs.

<a id="p9"></a>
### ↳ Rustdoc JSON
<https://docs.rs/about/rustdoc-json>

docs.rs builds & hosts the [`rustdoc` JSON](https://doc.rust-lang.org/rustdoc/unstable-features.html#json-output) output.
This structured version of the documentation can be used for inspecting the docs
and types of the crate in a programmatic way.
The JSON file you're downloading might have been built with an older version of `rustdoc`
so you might have to check the `format\_version` attribute to determine how to parse the structure.
The [`rustdoc-types`](https://docs.rs/rustdoc-types/) crate helps with this.
**
We started building rustdoc JSON on 2025-05-23. So any release before that won't have a download
available until our rebuilds reached that release.
**
## URLs
The download URLs can be generic or specific, depending on what you need. In case of rebuilds we
also keep old format versions around. **Until we rebuilt all releases, we might return
a `404 NOT FOUND` for some.**
By default we use `zstd` compression, which is more space efficient and faster to decompress. For
more limited environments we also started supporting `gzip` compression. You can receive gzip by
adding `.gz` to the given URL.
Here some URL examples you can use.
|URL|Redirects to JSON download of|
|[https://docs.rs/crate/clap/latest/json](https://docs.rs/crate/clap/latest/json)|latest version, default target, latest format-version|
|[https://docs.rs/crate/clap/latest/json.gz](https://docs.rs/crate/clap/latest/json.gz)|latest version, default target, latest format-version, gzip compression|
|[https://docs.rs/crate/clap/latest/json/42](https://docs.rs/crate/clap/latest/json/42)|latest version, default target, format-version 42|
|[https://docs.rs/crate/clap/\~4/json](https://docs.rs/crate/clap/~4/json)|latest v4 via semver, default target, latest format-version|
|[https://docs.rs/crate/clap/\~4/json.zst](https://docs.rs/crate/clap/~4/json.zst)|latest v4 via semver, default target, latest format-version, zstd compression|
|[https://docs.rs/crate/clap/latest/i686-pc-windows-msvc/json](https://docs.rs/crate/clap/latest/i686-pc-windows-msvc/json)|latest version, windows target, latest format-version|

<a id="p10"></a>
### ↳ Queue - Docs.rs
<https://docs.rs/releases/queue>

We continuously rebuild the latest versions for all crates so they can
benefit from new features in rustdoc.
There are currently 141 crates in the rebuild queue.
[Show](https://docs.rs/releases/queue?expand=1)

<a id="p11"></a>
## ↳ gpui - Rust
<https://docs.rs/gpui/0.2.2/gpui/>

Expand description
## [§](#welcome-to-gpui)Welcome to GPUI!
GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework
for Rust, designed to support a wide variety of applications.
### [§](#getting-started)Getting Started
GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You’ll also need to use the latest version of stable Rust and be on macOS or Linux. Add the following to your `Cargo.toml`:
```toml
gpui = { version = "*" }
```
* [Ownership and data flow](https://docs.rs/gpui/0.2.2/gpui/src/_ownership_and_data_flow.rs)
Everything in GPUI starts with an `Application`. You can create one with `Application::new()`, and kick off your application by passing a callback to `Application::run()`. Inside this callback, you can create a new window with `App::open\_window()`, and register your first root view. See [gpui.rs](https://www.gpui.rs/) for a complete example.
#### [§](#dependencies)Dependencies
GPUI has various system dependencies that it needs in order to work.
##### [§](#macos)macOS
On macOS, GPUI uses Metal for rendering. In order to use Metal, you need to do the following:
* Install [Xcode](https://apps.apple.com/us/app/xcode/id497799835?mt=12) from the macOS App Store, or from the [Apple Developer](https://developer.apple.com/download/all/) website. Note this requires a developer account.
>
> Ensure you launch Xcode after installing, and install the macOS components, which is the default option.
>
* Install [Xcode command line tools](https://developer.apple.com/xcode/resources/)
```bash
xcode-select --install
```
* Ensure that the Xcode command line tools are using your newly installed copy of Xcode:
```bash
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
```
### [§](#the-big-picture)The Big Picture
GPUI offers three different [registers](https://en.wikipedia.org/wiki/Register_(sociolinguistics)) depending on your needs:
* State management and communication with `Entity`’s. Whenever you need to store application state that communicates between different parts of your application, you’ll want to use GPUI’s entities. Entities are owned by GPUI and are only accessible through an owned smart pointer similar to an `Rc`. See the `app::context` module for more information.
* High level, declarative UI with views. All UI in GPUI starts with a view. A view is simply an `Entity` that can be rendered, by implementing the `Render` trait. At the start of each frame, GPUI will call this render method on the root view of a given window. Views build a tree of `elements`, lay them out and style them with a tailwind-style API, and then give them to GPUI to turn into pixels. See the `div` element for an all purpose swiss-army knife of rendering.
* Low level, imperative UI with Elements. Elements are the building blocks of UI in GPUI, and they provide a nice wrapper around an imperative API that provides as much flexibility and control as you need. Elements have total control over how they and their child elements are rendered and can be used for making efficient views into large lists, implement custom layouting for a code editor, and anything else you can think of. See the `element` module for more information.
Each of these registers has one or more corresponding contexts that can be accessed from all GPUI services. This context is your main interface to GPUI, and is used extensively throughout the framework.
### [§](#other-resources)Other Resources
In addition to the systems above, GPUI provides a range of smaller services that are useful for building complex applications:
* Actions are user-defined structs that are used for converting keystrokes into logical operations in your UI. Use this for implementing keyboard shortcuts, such as cmd-q. See the `action` module for more information.
* Platform services, such as `quit the app` or `open a URL` are available as methods on the `app::App`.
* An async executor that is integrated with the platform’s event loop. See the `executor` module for more information.,
* The `[gpui::test]` macro provides a convenient way to write tests for your GPUI applications. Tests also have their own kind of context, a `TestAppContext` which provides ways of simulating common platform input. See `app::test\_context` and `test` modules for more details.
Currently, the best way to learn about these APIs is to read the Zed source code, ask us about it at a fireside hack, or drop a question in the [Zed Discord](https://zed.dev/community-links). We’re working on improving the documentation, creating more examples, and will be publishing more guides to GPUI on our [blog](https://zed.dev/blog).
`pub use [http\_client](https://docs.rs/gpui_http_client/0.2.2/x86_64-unknown-linux-gnu/gpui_http_client/index.html);`[\_ownership\_and\_data\_flow](https://docs.rs/gpui/0.2.2/gpui/_ownership_and_data_flow/index.html)In GPUI, every model or view in the application is actually owned by a single top-level object called the `App`. When a new entity or view is created (referred to collectively as *entities*), the application is given ownership of their state to enable their participation in a variety of app services and interaction with other entities.[colors](https://docs.rs/gpui/0.2.2/gpui/colors/index.html)The default colors used by GPUI.[inspector\_reflection](https://docs.rs/gpui/0.2.2/gpui/inspector_reflection/index.html)Provides definitions used by `#[derive\_inspector\_reflection]`.[prelude](https://docs.rs/gpui/0.2.2/gpui/prelude/index.html)The GPUI prelude is a collection of traits and types that are widely used
throughout the library. It is recommended to import this prelude into your
application to avoid having to import each trait individually.[styled\_reflection](https://docs.rs/gpui/0.2.2/gpui/styled_reflection/index.html)Implements function reflection[actions](https://docs.rs/gpui/0.2.2/gpui/macro.actions.html)Defines and registers unit structs that can be used as actions. For more complex data types, derive `Action`.[border\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.border_style_methods.html)Generates methods for border styles.[box\_shadow\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.box_shadow_style_methods.html)Generates methods for box shadow styles.[cursor\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.cursor_style_methods.html)Generates methods for cursor styles.[margin\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.margin_style_methods.html)Generates methods for margin styles.[overflow\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.overflow_style_methods.html)Generates methods for overflow styles.[padding\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.padding_style_methods.html)Generates methods for padding styles.[position\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.position_style_methods.html)Generates methods for position styles.[register\_action](https://docs.rs/gpui/0.2.2/gpui/macro.register_action.html)This can be used to register an action with the GPUI runtime when you want to manually implement
the `Action` trait. Typically you should use the `Action` derive macro or `actions!` macro
instead.[visibility\_style\_methods](https://docs.rs/gpui/0.2.2/gpui/macro.visibility_style_methods.html)Generates methods for visibility styles.[Anchored](https://docs.rs/gpui/0.2.2/gpui/struct.Anchored.html)An anchored element that can be used to display UI that
will avoid overflowing the window bounds.[AnchoredState](https://docs.rs/gpui/0.2.2/gpui/struct.AnchoredState.html)The state that the anchored element element uses to track its children.[Animation](https://docs.rs/gpui/0.2.2/gpui/struct.Animation.html)An animation that can be applied to an element.[AnimationElement](https://docs.rs/gpui/0.2.2/gpui/struct.AnimationElement.html)A GPUI element that applies an animation to another element[AnyDrag](https://docs.rs/gpui/0.2.2/gpui/struct.AnyDrag.html)Contains state associated with an active drag operation, started by dragging an element
within the window or by dragging into the app from the underlying platform.[AnyElement](https://docs.rs/gpui/0.2.2/gpui/struct.AnyElement.html)A dynamically typed element that can be used to store any element type.[AnyEntity](https://docs.rs/gpui/0.2.2/gpui/struct.AnyEntity.html)A dynamically typed reference to a entity, which can be downcast into a `Entity\<T\>`.[AnyImageCache](https://docs.rs/gpui/0.2.2/gpui/struct.AnyImageCache.html)A dynamically typed image cache, which can be used to store any image cache[AnyTooltip](https://docs.rs/gpui/0.2.2/gpui/struct.AnyTooltip.html)Contains state associated with a tooltip. You’ll only need this struct if you’re implementing
tooltip behavior on a custom element. Otherwise, use [Div::tooltip](https://docs.rs/gpui/0.2.2/gpui/struct.Interactivity.html#method.tooltip).[AnyView](https://docs.rs/gpui/0.2.2/gpui/struct.AnyView.html)A dynamically-typed handle to a view, which can be downcast to a [Entity](https://docs.rs/gpui/0.2.2/gpui/struct.Entity.html) for a specific type.[AnyWeakEntity](https://docs.rs/gpui/0.2.2/gpui/struct.AnyWeakEntity.html)A type erased, weak reference to a entity.[AnyWeakView](https://docs.rs/gpui/0.2.2/gpui/struct.AnyWeakView.html)A weak, dynamically-typed view handle that does not prevent the view from being released.[AnyWindowHandle](https://docs.rs/gpui/0.2.2/gpui/struct.AnyWindowHandle.html)A handle to a window with any root view type, which can be downcast to a window with a specific root view type.[App](https://docs.rs/gpui/0.2.2/gpui/struct.App.html)Contains the state of the full application, and passed as a reference to a variety of callbacks.
Other [Context](https://docs.rs/gpui/0.2.2/gpui/struct.Context.html) derefs to this type.
You need a reference to an `App` to access the state of a [Entity](https://docs.rs/gpui/0.2.2/gpui/struct.Entity.html).[Application](https://docs.rs/gpui/0.2.2/gpui/struct.Application.html)A reference to a GPUI application, typically constructed in the `main` function of your app.
You won’t interact with this type much outside of initial configuration and startup.[ArenaClearNeeded](https://docs.rs/gpui/0.2.2/gpui/struct.ArenaClearNeeded.html)Returned when the element arena has been used and so must be cleared before the next draw.[AsyncApp](https://docs.rs/gpui/0.2.2/gpui/struct.AsyncApp.html)An async-friendly version of [App](https://docs.rs/gpui/0.2.2/gpui/struct.App.html) with a static lifetime so it can be held across `await` points in async code.
You’re provided with an instance when calling [App::spawn](https://docs.rs/gpui/0.2.2/gpui/struct.App.html#method.spawn), and you can also create one with [App::to\_async](https://docs.rs/gpui/0.2.2/gpui/struct.App.html#method.to_async).
Internally, this holds a weak reference to an `App`, so its methods are fallible to protect against cases where the [App](https://docs.rs/gpui/0.2.2/gpui/struct.App.html) is dropped.[AsyncWindowContext](https://docs.rs/gpui/0.2.2/gpui/struct.AsyncWindowContext.html)A cloneable, owned handle to the application context,
composed with the window associated with the current task.[Background](https://docs.rs/gpui/0.2.2/gpui/struct.Background.html)A background color, which can be either a solid color or a linear gradient.[BackgroundExecutor](https://docs.rs/gpui/0.2.2/gpui/struct.BackgroundExecutor.html)A pointer to the executor that is currently running,
for spawning background tasks.[BindingIndex](https://docs.rs/gpui/0.2.2/gpui/struct.BindingIndex.html)Index of a binding within a keymap.[Boundary](https://docs.rs/gpui/0.2.2/gpui/struct.Boundary.html)A boundary between two lines of text.[Bounds](https://docs.rs/gpui/0.2.2/gpui/struct.Bounds.html)Represents a rectangular area in a 2D space with an origin point and a size.[BoundsRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.BoundsRefinement.html)A refinable version of [`#ident`], see that documentation for details.[BoxShadow](https://docs.rs/gpui/0.2.2/gpui/struct.BoxShadow.html)The possible values of the box-shadow property[Canvas](https://docs.rs/gpui/0.2.2/gpui/struct.Canvas.html)A canvas element, meant for accessing the low level paint API without defining a whole
custom element[Capslock](https://docs.rs/gpui/0.2.2/gpui/struct.Capslock.html)The state of the capslock key at some point in time[Cascade](https://docs.rs/gpui/0.2.2/gpui/struct.Cascade.html)A cascade of refinements that can be merged in priority order.[CascadeSlot](https://docs.rs/gpui/0.2.2/gpui/struct.CascadeSlot.html)A handle to a specific slot in a cascade.[ClipboardItem](https://docs.rs/gpui/0.2.2/gpui/struct.ClipboardItem.html)A clipboard item that should be copied to the clipboard[ClipboardString](https://docs.rs/gpui/0.2.2/gpui/struct.ClipboardString.html)A clipboard item that should be copied to the clipboard[ContentMask](https://docs.rs/gpui/0.2.2/gpui/struct.ContentMask.html)Indicates which region of the window is visible. Content falling outside of this mask will not be
rendered. Currently, only rectangular content masks are supported, but we give the mask its own type
to leave room to support more complex shapes in the future.[Context](https://docs.rs/gpui/0.2.2/gpui/struct.Context.html)The app context, with specialized behavior for the given entity.[ContextEntry](https://docs.rs/gpui/0.2.2/gpui/struct.ContextEntry.html)An entry in a KeyContext[Corners](https://docs.rs/gpui/0.2.2/gpui/struct.Corners.html)Represents the corners of a box in a 2D space, such as border radius.[CornersRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.CornersRefinement.html)A refinable version of [`#ident`], see that documentation for details.[DebugBelow](https://docs.rs/gpui/0.2.2/gpui/struct.DebugBelow.html)Use this struct for interfacing with the ‘debug\_below’ styling from your own elements.
If a parent element has this style set on it, then this struct will be set as a global in
GPUI.[DecorationRun](https://docs.rs/gpui/0.2.2/gpui/struct.DecorationRun.html)Set the text decoration for a run of text.[Deferred](https://docs.rs/gpui/0.2.2/gpui/struct.Deferred.html)An element which delays the painting of its child until after all of
its ancestors, while keeping its layout as part of the current element tree.[DeferredScrollToItem](https://docs.rs/gpui/0.2.2/gpui/struct.DeferredScrollToItem.html)[DevicePixels](https://docs.rs/gpui/0.2.2/gpui/struct.DevicePixels.html)Represents physical pixels on the display.[DismissEvent](https://docs.rs/gpui/0.2.2/gpui/struct.DismissEvent.html)Emitted by implementers of [`ManagedView`](https://docs.rs/gpui/0.2.2/gpui/trait.ManagedView.html) to indicate the view should be dismissed, such as when a view is presented as a modal.[DisplayId](https://docs.rs/gpui/0.2.2/gpui/struct.DisplayId.html)An opaque identifier for a hardware display[Div](https://docs.rs/gpui/0.2.2/gpui/struct.Div.html)A [`Div`](https://docs.rs/gpui/0.2.2/gpui/struct.Div.html) element, the all-in-one element for building complex UIs in GPUI[DivFrameState](https://docs.rs/gpui/0.2.2/gpui/struct.DivFrameState.html)A frame state for a `Div` element, which contains layout IDs for its children.[DivInspectorState](https://docs.rs/gpui/0.2.2/gpui/struct.DivInspectorState.html)Interactivity state displayed an manipulated in the inspector.[DragMoveEvent](https://docs.rs/gpui/0.2.2/gpui/struct.DragMoveEvent.html)An event for when a drag is moving over this element, with the given state type.[Drawable](https://docs.rs/gpui/0.2.2/gpui/struct.Drawable.html)A wrapper around an implementer of [`Element`](https://docs.rs/gpui/0.2.2/gpui/trait.Element.html) that allows it to be drawn in a window.[DummyKeyboardMapper](https://docs.rs/gpui/0.2.2/gpui/struct.DummyKeyboardMapper.html)A dummy implementation of the platform keyboard mapper[Edges](https://docs.rs/gpui/0.2.2/gpui/struct.Edges.html)Represents the edges of a box in a 2D space, such as padding or margin.[EdgesRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.EdgesRefinement.html)A refinable version of [`#ident`], see that documentation for details.[ElementClickedState](https://docs.rs/gpui/0.2.2/gpui/struct.ElementClickedState.html)Whether or not the element or a group that contains it is clicked by the mouse.[ElementInputHandler](https://docs.rs/gpui/0.2.2/gpui/struct.ElementInputHandler.html)The canonical implementation of [`crate::PlatformInputHandler`]. Call [`Window::handle\_input`](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html#method.handle_input)
with an instance during your element’s paint.[Empty](https://docs.rs/gpui/0.2.2/gpui/struct.Empty.html)The empty element, which renders nothing.[EmptyView](https://docs.rs/gpui/0.2.2/gpui/struct.EmptyView.html)A view that renders nothing[Entity](https://docs.rs/gpui/0.2.2/gpui/struct.Entity.html)A strong, well-typed reference to a struct which is managed
by GPUI[EntityId](https://docs.rs/gpui/0.2.2/gpui/struct.EntityId.html)A unique identifier for a entity across the application.[ExternalPaths](https://docs.rs/gpui/0.2.2/gpui/struct.ExternalPaths.html)A collection of paths from the platform, such as from a file drop.[FallbackPromptRenderer](https://docs.rs/gpui/0.2.2/gpui/struct.FallbackPromptRenderer.html)The default GPUI fallback for rendering prompts, when the platform doesn’t support it.[FillOptions](https://docs.rs/gpui/0.2.2/gpui/struct.FillOptions.html)Parameters for the fill tessellator.[FocusHandle](https://docs.rs/gpui/0.2.2/gpui/struct.FocusHandle.html)A handle which can be used to track and manipulate the focused element in a window.[FocusId](https://docs.rs/gpui/0.2.2/gpui/struct.FocusId.html)A globally unique identifier for a focusable element.[FocusOutEvent](https://docs.rs/gpui/0.2.2/gpui/struct.FocusOutEvent.html)This is provided when subscribing for `Context::on\_focus\_out` events.[Font](https://docs.rs/gpui/0.2.2/gpui/struct.Font.html)The configuration details for identifying a specific font.[FontFallbacks](https://docs.rs/gpui/0.2.2/gpui/struct.FontFallbacks.html)The fallback fonts that can be configured for a given font.
Fallback fonts family names are stored here.[FontFamilyId](https://docs.rs/gpui/0.2.2/gpui/struct.FontFamilyId.html)An opaque identifier for a specific font family.[FontFeatures](https://docs.rs/gpui/0.2.2/gpui/struct.FontFeatures.html)The OpenType features that can be configured for a given font.[FontId](https://docs.rs/gpui/0.2.2/gpui/struct.FontId.html)An opaque identifier for a specific font.[FontMetrics](https://docs.rs/gpui/0.2.2/gpui/struct.FontMetrics.html)A struct for storing font metrics.
It is used to define the measurements of a typeface.[FontRun](https://docs.rs/gpui/0.2.2/gpui/struct.FontRun.html)A run of text with a single font.[FontWeight](https://docs.rs/gpui/0.2.2/gpui/struct.FontWeight.html)The degree of blackness or stroke thickness of a font. This value ranges from 100.0 to 900.0,
with 400.0 as normal.[ForegroundExecutor](https://docs.rs/gpui/0.2.2/gpui/struct.ForegroundExecutor.html)A pointer to the executor that is currently running,
for spawning tasks on the main thread.[GlobalElementId](https://docs.rs/gpui/0.2.2/gpui/struct.GlobalElementId.html)A globally unique identifier for an element, used to track state across frames.[GlyphId](https://docs.rs/gpui/0.2.2/gpui/struct.GlyphId.html)An identifier for a specific glyph, as returned by [`WindowTextSystem::layout\_line`](https://docs.rs/gpui/0.2.2/gpui/struct.WindowTextSystem.html#method.layout_line).[GpuSpecs](https://docs.rs/gpui/0.2.2/gpui/struct.GpuSpecs.html)Information about the GPU GPUI is running on.[GpuiBorrow](https://docs.rs/gpui/0.2.2/gpui/struct.GpuiBorrow.html)A mutable reference to an entity owned by GPUI[GridLocation](https://docs.rs/gpui/0.2.2/gpui/struct.GridLocation.html)A location in a grid layout.[GroupStyle](https://docs.rs/gpui/0.2.2/gpui/struct.GroupStyle.html)The styling information for a given group.[HighlightStyle](https://docs.rs/gpui/0.2.2/gpui/struct.HighlightStyle.html)A highlight style to apply, similar to a `TextStyle` except
for a single font, uniformly sized and spaced text.[Hitbox](https://docs.rs/gpui/0.2.2/gpui/struct.Hitbox.html)A rectangular region that potentially blocks hitboxes inserted prior.
See [Window::insert\_hitbox](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html#method.insert_hitbox) for more details.[HitboxId](https://docs.rs/gpui/0.2.2/gpui/struct.HitboxId.html)An identifier for a [Hitbox](https://docs.rs/gpui/0.2.2/gpui/struct.Hitbox.html) which also includes [HitboxBehavior](https://docs.rs/gpui/0.2.2/gpui/enum.HitboxBehavior.html).[Hsla](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)An HSLA color[Image](https://docs.rs/gpui/0.2.2/gpui/struct.Image.html)An image, with a format and certain bytes[ImageCacheElement](https://docs.rs/gpui/0.2.2/gpui/struct.ImageCacheElement.html)An image cache element.[ImageFormatIter](https://docs.rs/gpui/0.2.2/gpui/struct.ImageFormatIter.html)An iterator over the variants of [ImageFormat](https://docs.rs/gpui/0.2.2/gpui/enum.ImageFormat.html)[ImageId](https://docs.rs/gpui/0.2.2/gpui/struct.ImageId.html)A unique identifier for the image cache[ImageStyle](https://docs.rs/gpui/0.2.2/gpui/struct.ImageStyle.html)The style of an image element.[Img](https://docs.rs/gpui/0.2.2/gpui/struct.Img.html)An image element.[ImgLayoutState](https://docs.rs/gpui/0.2.2/gpui/struct.ImgLayoutState.html)The image layout state between frames[Inspector](https://docs.rs/gpui/0.2.2/gpui/struct.Inspector.html)Manages inspector state - which element is currently selected and whether the inspector is
in picking mode.[InspectorElementId](https://docs.rs/gpui/0.2.2/gpui/struct.InspectorElementId.html)A unique identifier for an element that can be inspected.[InspectorElementPath](https://docs.rs/gpui/0.2.2/gpui/struct.InspectorElementPath.html)`GlobalElementId` qualified by source location of element construction.[InteractiveElementState](https://docs.rs/gpui/0.2.2/gpui/struct.InteractiveElementState.html)The per-frame state of an interactive element. Used for tracking stateful interactions like clicks
and scroll offsets.[InteractiveText](https://docs.rs/gpui/0.2.2/gpui/struct.InteractiveText.html)A text element that can be interacted with.[Interactivity](https://docs.rs/gpui/0.2.2/gpui/struct.Interactivity.html)The interactivity struct. Powers all of the general-purpose
interactivity in the `Div` element.[InvalidKeystrokeError](https://docs.rs/gpui/0.2.2/gpui/struct.InvalidKeystrokeError.html)Error type for `Keystroke::parse`. This is used instead of `anyhow::Error` so that Zed can use
markdown to display it.[ItemSize](https://docs.rs/gpui/0.2.2/gpui/struct.ItemSize.html)The size of the item and its contents.[KeyBinding](https://docs.rs/gpui/0.2.2/gpui/struct.KeyBinding.html)A keybinding and its associated metadata, from the keymap.[KeyBindingMetaIndex](https://docs.rs/gpui/0.2.2/gpui/struct.KeyBindingMetaIndex.html)A unique identifier for retrieval of metadata associated with a key binding.
Intended to be used as an index or key into a user-defined store of metadata
associated with the binding, such as the source of the binding.[KeyContext](https://docs.rs/gpui/0.2.2/gpui/struct.KeyContext.html)A datastructure for resolving whether an action should be dispatched
at this point in the element tree. Contains a set of identifiers
and/or key value pairs representing the current context for the
keymap.[KeyDownEvent](https://docs.rs/gpui/0.2.2/gpui/struct.KeyDownEvent.html)The key down event equivalent for the platform.[KeyUpEvent](https://docs.rs/gpui/0.2.2/gpui/struct.KeyUpEvent.html)The key up event equivalent for the platform.[KeybindingKeystroke](https://docs.rs/gpui/0.2.2/gpui/struct.KeybindingKeystroke.html)Represents a keystroke that can be used in keybindings and displayed to the user.[KeyboardClickEvent](https://docs.rs/gpui/0.2.2/gpui/struct.KeyboardClickEvent.html)A click event that was generated by a keyboard button being pressed and released.[Keymap](https://docs.rs/gpui/0.2.2/gpui/struct.Keymap.html)A collection of key bindings for the user’s application.[KeymapVersion](https://docs.rs/gpui/0.2.2/gpui/struct.KeymapVersion.html)An opaque identifier of which version of the keymap is currently active.
The keymap’s version is changed whenever bindings are added or removed.[Keystroke](https://docs.rs/gpui/0.2.2/gpui/struct.Keystroke.html)A keystroke and associated metadata generated by the platform[KeystrokeEvent](https://docs.rs/gpui/0.2.2/gpui/struct.KeystrokeEvent.html)A keystroke event, and potentially the associated action[LayoutId](https://docs.rs/gpui/0.2.2/gpui/struct.LayoutId.html)A unique identifier for a layout node, generated when requesting a layout from Taffy[LineLayout](https://docs.rs/gpui/0.2.2/gpui/struct.LineLayout.html)A laid out and styled line of text[LineWrapper](https://docs.rs/gpui/0.2.2/gpui/struct.LineWrapper.html)The GPUI line wrapper, used to wrap lines of text to a given width.[LineWrapperHandle](https://docs.rs/gpui/0.2.2/gpui/struct.LineWrapperHandle.html)A handle into the text system, which can be used to compute the wrapped layout of text[LinearColorStop](https://docs.rs/gpui/0.2.2/gpui/struct.LinearColorStop.html)A color stop in a linear gradient.[List](https://docs.rs/gpui/0.2.2/gpui/struct.List.html)A list element[ListOffset](https://docs.rs/gpui/0.2.2/gpui/struct.ListOffset.html)An offset into the list’s items, in terms of the item index and the number
of pixels off the top left of the item.[ListPrepaintState](https://docs.rs/gpui/0.2.2/gpui/struct.ListPrepaintState.html)Frame state used by the [List](https://docs.rs/gpui/0.2.2/gpui/struct.List.html) element after layout.[ListScrollEvent](https://docs.rs/gpui/0.2.2/gpui/struct.ListScrollEvent.html)A scroll event that has been converted to be in terms of the list’s items.[ListState](https://docs.rs/gpui/0.2.2/gpui/struct.ListState.html)The list state that views must hold on behalf of the list element.[Menu](https://docs.rs/gpui/0.2.2/gpui/struct.Menu.html)A menu of the application, either a main menu or a submenu[Modifiers](https://docs.rs/gpui/0.2.2/gpui/struct.Modifiers.html)The state of the modifier keys at some point in time[ModifiersChangedEvent](https://docs.rs/gpui/0.2.2/gpui/struct.ModifiersChangedEvent.html)The modifiers changed event equivalent for the platform.[MouseClickEvent](https://docs.rs/gpui/0.2.2/gpui/struct.MouseClickEvent.html)A click event, generated when a mouse button is pressed and released.[MouseDownEvent](https://docs.rs/gpui/0.2.2/gpui/struct.MouseDownEvent.html)A mouse down event from the platform[MouseExitEvent](https://docs.rs/gpui/0.2.2/gpui/struct.MouseExitEvent.html)A mouse exit event from the platform, generated when the mouse leaves the window.[MouseMoveEvent](https://docs.rs/gpui/0.2.2/gpui/struct.MouseMoveEvent.html)A mouse move event from the platform[MouseUpEvent](https://docs.rs/gpui/0.2.2/gpui/struct.MouseUpEvent.html)A mouse up event from the platform[NoAction](https://docs.rs/gpui/0.2.2/gpui/struct.NoAction.html)Action with special handling which unbinds the keybinding this is associated with,
if it is the highest precedence match.[OsMenu](https://docs.rs/gpui/0.2.2/gpui/struct.OsMenu.html)OS menus are menus that are recognized by the operating system
This allows the operating system to provide specialized items for
these menus[OwnedMenu](https://docs.rs/gpui/0.2.2/gpui/struct.OwnedMenu.html)A menu of the application, either a main menu or a submenu[OwnedOsMenu](https://docs.rs/gpui/0.2.2/gpui/struct.OwnedOsMenu.html)OS menus are menus that are recognized by the operating system
This allows the operating system to provide specialized items for
these menus[PaintQuad](https://docs.rs/gpui/0.2.2/gpui/struct.PaintQuad.html)A rectangle to be rendered in the window at the given position and size.
Passed as an argument [`Window::paint\_quad`](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html#method.paint_quad).[Path](https://docs.rs/gpui/0.2.2/gpui/struct.Path.html)A line made up of a series of vertices and control points.[PathBuilder](https://docs.rs/gpui/0.2.2/gpui/struct.PathBuilder.html)A [`Path`](https://docs.rs/gpui/0.2.2/gpui/struct.Path.html) builder.[PathPromptOptions](https://docs.rs/gpui/0.2.2/gpui/struct.PathPromptOptions.html)The options that can be configured for a file dialog prompt[Percentage](https://docs.rs/gpui/0.2.2/gpui/struct.Percentage.html)A type representing a percentage value.[Pixels](https://docs.rs/gpui/0.2.2/gpui/struct.Pixels.html)Represents a length in pixels, the base unit of measurement in the UI framework.[Point](https://docs.rs/gpui/0.2.2/gpui/struct.Point.html)Describes a location in a 2D cartesian space.[PointRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.PointRefinement.html)A refinable version of [`#ident`], see that documentation for details.[PromptHandle](https://docs.rs/gpui/0.2.2/gpui/struct.PromptHandle.html)A handle to a prompt that can be used to interact with it.[PromptResponse](https://docs.rs/gpui/0.2.2/gpui/struct.PromptResponse.html)The event emitted when a prompt’s option is selected.
The usize is the index of the selected option, from the actions
passed to the prompt.[Radians](https://docs.rs/gpui/0.2.2/gpui/struct.Radians.html)Represents an angle in Radians[Rems](https://docs.rs/gpui/0.2.2/gpui/struct.Rems.html)Represents a length in rems, a unit based on the font-size of the window, which can be assigned with [`Window::set\_rem\_size`](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html#method.set_rem_size).[RenderImage](https://docs.rs/gpui/0.2.2/gpui/struct.RenderImage.html)A cached and processed image, in BGRA format[RenderablePromptHandle](https://docs.rs/gpui/0.2.2/gpui/struct.RenderablePromptHandle.html)A prompt handle capable of being rendered in a window.[Reservation](https://docs.rs/gpui/0.2.2/gpui/struct.Reservation.html)Returned by [Context::reserve\_entity](https://docs.rs/gpui/0.2.2/gpui/struct.Context.html#method.reserve_entity) to later be passed to [Context::insert\_entity](https://docs.rs/gpui/0.2.2/gpui/struct.Context.html#method.insert_entity).
Allows you to obtain the [EntityId](https://docs.rs/gpui/0.2.2/gpui/struct.EntityId.html) for a entity before it is created.[RetainAllImageCache](https://docs.rs/gpui/0.2.2/gpui/struct.RetainAllImageCache.html)An implementation of ImageCache, that uses an LRU caching strategy to unload images when the cache is full[RetainAllImageCacheProvider](https://docs.rs/gpui/0.2.2/gpui/struct.RetainAllImageCacheProvider.html)A provider struct for creating a retain-all image cache inline[Rgba](https://docs.rs/gpui/0.2.2/gpui/struct.Rgba.html)An RGBA color[ScaledPixels](https://docs.rs/gpui/0.2.2/gpui/struct.ScaledPixels.html)Represents scaled pixels that take into account the device’s scale factor.[Scope](https://docs.rs/gpui/0.2.2/gpui/struct.Scope.html)Scope manages a set of tasks that are enqueued and waited on together. See [`BackgroundExecutor::scoped`](https://docs.rs/gpui/0.2.2/gpui/struct.BackgroundExecutor.html#method.scoped).[ScreenCaptureFrame](https://docs.rs/gpui/0.2.2/gpui/struct.ScreenCaptureFrame.html)A frame of video captured from a screen.[ScrollAnchor](https://docs.rs/gpui/0.2.2/gpui/struct.ScrollAnchor.html)Represents an element that can be scrolled *to* in its parent element.
Contrary to [ScrollHandle::scroll\_to\_active\_item](https://docs.rs/gpui/0.2.2/gpui/struct.ScrollHandle.html#method.scroll_to_active_item), an anchored element does not have to be an immediate child of the parent.[ScrollHandle](https://docs.rs/gpui/0.2.2/gpui/struct.ScrollHandle.html)A handle to the scrollable aspects of an element.
Used for accessing scroll state, like the current scroll offset,
and for mutating the scroll state, like scrolling to a specific child.[ScrollWheelEvent](https://docs.rs/gpui/0.2.2/gpui/struct.ScrollWheelEvent.html)A mouse wheel event from the platform[SemanticVersion](https://docs.rs/gpui/0.2.2/gpui/struct.SemanticVersion.html)A [semantic version](https://semver.org/) number.[ShapedGlyph](https://docs.rs/gpui/0.2.2/gpui/struct.ShapedGlyph.html)A single glyph, ready to paint.[ShapedLine](https://docs.rs/gpui/0.2.2/gpui/struct.ShapedLine.html)A line of text that has been shaped and decorated.[ShapedRun](https://docs.rs/gpui/0.2.2/gpui/struct.ShapedRun.html)A run of text that has been shaped .[SharedString](https://docs.rs/gpui/0.2.2/gpui/struct.SharedString.html)A shared string is an immutable string that can be cheaply cloned in GPUI
tasks. Essentially an abstraction over an `Arc\<str\>` and `&'static str`,[SharedUri](https://docs.rs/gpui/0.2.2/gpui/struct.SharedUri.html)A [`SharedString`](https://docs.rs/gpui/0.2.2/gpui/struct.SharedString.html) containing a URI.[Size](https://docs.rs/gpui/0.2.2/gpui/struct.Size.html)A structure representing a two-dimensional size with width and height in a given unit.[SizeRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.SizeRefinement.html)A refinable version of [`#ident`], see that documentation for details.[SourceMetadata](https://docs.rs/gpui/0.2.2/gpui/struct.SourceMetadata.html)Metadata for a given [ScreenCaptureSource](https://docs.rs/gpui/0.2.2/gpui/trait.ScreenCaptureSource.html)[Stateful](https://docs.rs/gpui/0.2.2/gpui/struct.Stateful.html)A wrapper around an element that can store state, produced after assigning an ElementId.[StrikethroughStyle](https://docs.rs/gpui/0.2.2/gpui/struct.StrikethroughStyle.html)The properties that can be applied to a strikethrough.[StrikethroughStyleRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.StrikethroughStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[StrokeOptions](https://docs.rs/gpui/0.2.2/gpui/struct.StrokeOptions.html)Parameters for the tessellator.[Style](https://docs.rs/gpui/0.2.2/gpui/struct.Style.html)The CSS styling that can be applied to an element via the `Styled` trait[StyleRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.StyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[StyledText](https://docs.rs/gpui/0.2.2/gpui/struct.StyledText.html)Renders text with runs of different styles.[Subscription](https://docs.rs/gpui/0.2.2/gpui/struct.Subscription.html)A handle to a subscription created by GPUI. When dropped, the subscription
is cancelled and the callback will no longer be invoked.[Surface](https://docs.rs/gpui/0.2.2/gpui/struct.Surface.html)A surface element.[Svg](https://docs.rs/gpui/0.2.2/gpui/struct.Svg.html)An SVG element.[SystemWindowTabController](https://docs.rs/gpui/0.2.2/gpui/struct.SystemWindowTabController.html)A controller for managing window tabs.[Task](https://docs.rs/gpui/0.2.2/gpui/struct.Task.html)Task is a primitive that allows work to happen in the background.[TaskLabel](https://docs.rs/gpui/0.2.2/gpui/struct.TaskLabel.html)A task label is an opaque identifier that you can use to
refer to a task in tests.[TextLayout](https://docs.rs/gpui/0.2.2/gpui/struct.TextLayout.html)The Layout for TextElement. This can be used to map indices to pixels and vice versa.[TextRun](https://docs.rs/gpui/0.2.2/gpui/struct.TextRun.html)A styled run of text, for use in [`crate::TextLayout`](https://docs.rs/gpui/0.2.2/gpui/struct.TextLayout.html).[TextStyle](https://docs.rs/gpui/0.2.2/gpui/struct.TextStyle.html)The properties that can be used to style text in GPUI[TextStyleRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.TextStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[TextSystem](https://docs.rs/gpui/0.2.2/gpui/struct.TextSystem.html)The GPUI text rendering sub system.[Tiling](https://docs.rs/gpui/0.2.2/gpui/struct.Tiling.html)A type to describe which sides of the window are currently tiled in some way[Timeout](https://docs.rs/gpui/0.2.2/gpui/struct.Timeout.html)Error returned by with\_timeout when the timeout duration elapsed before the future resolved[Timer](https://docs.rs/gpui/0.2.2/gpui/struct.Timer.html)A future or stream that emits timed events.[TitlebarOptions](https://docs.rs/gpui/0.2.2/gpui/struct.TitlebarOptions.html)The options that can be configured for a window’s titlebar[TooltipId](https://docs.rs/gpui/0.2.2/gpui/struct.TooltipId.html)An identifier for a tooltip.[Transformation](https://docs.rs/gpui/0.2.2/gpui/struct.Transformation.html)A transformation to apply to an SVG element.[TransformationMatrix](https://docs.rs/gpui/0.2.2/gpui/struct.TransformationMatrix.html)A data type representing a 2 dimensional transformation that can be applied to an element.[UTF16Selection](https://docs.rs/gpui/0.2.2/gpui/struct.UTF16Selection.html)A struct representing a selection in a text buffer, in UTF16 characters.
This is different from a range because the head may be before the tail.[UnderlineStyle](https://docs.rs/gpui/0.2.2/gpui/struct.UnderlineStyle.html)The properties that can be applied to an underline.[UnderlineStyleRefinement](https://docs.rs/gpui/0.2.2/gpui/struct.UnderlineStyleRefinement.html)A refinable version of [`#ident`], see that documentation for details.[UniformList](https://docs.rs/gpui/0.2.2/gpui/struct.UniformList.html)A list element for efficiently laying out and displaying a list of uniform-height elements.[UniformListFrameState](https://docs.rs/gpui/0.2.2/gpui/struct.UniformListFrameState.html)Frame state used by the [UniformList](https://docs.rs/gpui/0.2.2/gpui/struct.UniformList.html).[UniformListScrollHandle](https://docs.rs/gpui/0.2.2/gpui/struct.UniformListScrollHandle.html)A handle for controlling the scroll position of a uniform list.
This should be stored in your view and passed to the uniform\_list on each frame.[UniformListScrollState](https://docs.rs/gpui/0.2.2/gpui/struct.UniformListScrollState.html)[WeakEntity](https://docs.rs/gpui/0.2.2/gpui/struct.WeakEntity.html)A weak reference to a entity of the given type.[WeakFocusHandle](https://docs.rs/gpui/0.2.2/gpui/struct.WeakFocusHandle.html)A weak reference to a focus handle.[Window](https://docs.rs/gpui/0.2.2/gpui/struct.Window.html)Holds the state for a specific window.[WindowControls](https://docs.rs/gpui/0.2.2/gpui/struct.WindowControls.html)What window controls this platform supports[WindowHandle](https://docs.rs/gpui/0.2.2/gpui/struct.WindowHandle.html)A handle to a window with a specific root view type.
Note that this does not keep the window alive on its own.[WindowId](https://docs.rs/gpui/0.2.2/gpui/struct.WindowId.html)A unique identifier for a window.[WindowOptions](https://docs.rs/gpui/0.2.2/gpui/struct.WindowOptions.html)The variables that can be configured when creating a new window[WindowTextSystem](https://docs.rs/gpui/0.2.2/gpui/struct.WindowTextSystem.html)The GPUI text layout subsystem.[WrapBoundary](https://docs.rs/gpui/0.2.2/gpui/struct.WrapBoundary.html)A boundary at which a line was wrapped[WrappedLine](https://docs.rs/gpui/0.2.2/gpui/struct.WrappedLine.html)A line of text that has been shaped, decorated, and wrapped by the text layout system.[WrappedLineLayout](https://docs.rs/gpui/0.2.2/gpui/struct.WrappedLineLayout.html)A line of text that has been wrapped to fit a given width[AbsoluteLength](https://docs.rs/gpui/0.2.2/gpui/enum.AbsoluteLength.html)Represents an absolute length in pixels or rems.[ActionBuildError](https://docs.rs/gpui/0.2.2/gpui/enum.ActionBuildError.html)Error type for `Keystroke::parse`. This is used instead of `anyhow::Error` so that Zed can use
markdown to display it.[AlignContent](https://docs.rs/gpui/0.2.2/gpui/enum.AlignContent.html)Sets the distribution of space between and around content items
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[AlignItems](https://docs.rs/gpui/0.2.2/gpui/enum.AlignItems.html)Used to control how child nodes are aligned.
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[AnchoredFitMode](https://docs.rs/gpui/0.2.2/gpui/enum.AnchoredFitMode.html)Which algorithm to use when fitting the anchored element to be inside the window.[AnchoredPositionMode](https://docs.rs/gpui/0.2.2/gpui/enum.AnchoredPositionMode.html)Which algorithm to use when positioning the anchored element.[ArcCow](https://docs.rs/gpui/0.2.2/gpui/enum.ArcCow.html)[AssetLogger](https://docs.rs/gpui/0.2.2/gpui/enum.AssetLogger.html)An asset Loader which logs the [`Err`](https://doc.rust-lang.org/nightly/core/result/enum.Result.html#variant.Err) variant of a [`Result`](https://doc.rust-lang.org/nightly/core/result/enum.Result.html) during loading[AvailableSpace](https://docs.rs/gpui/0.2.2/gpui/enum.AvailableSpace.html)The space available for an element to be laid out in[Axis](https://docs.rs/gpui/0.2.2/gpui/enum.Axis.html)Axis in a 2D cartesian space.[BorderStyle](https://docs.rs/gpui/0.2.2/gpui/enum.BorderStyle.html)The style of a border.[ClickEvent](https://docs.rs/gpui/0.2.2/gpui/enum.ClickEvent.html)A click event, generated when a mouse button or keyboard button is pressed and released.[ClipboardEntry](https://docs.rs/gpui/0.2.2/gpui/enum.ClipboardEntry.html)Either a ClipboardString or a ClipboardImage[ColorSpace](https://docs.rs/gpui/0.2.2/gpui/enum.ColorSpace.html)A color space for color interpolation.[Corner](https://docs.rs/gpui/0.2.2/gpui/enum.Corner.html)Identifies a corner of a 2d box.[CursorStyle](https://docs.rs/gpui/0.2.2/gpui/enum.CursorStyle.html)The style of the cursor (pointer)[Decorations](https://docs.rs/gpui/0.2.2/gpui/enum.Decorations.html)A type to describe how this window is currently configured[DefiniteLength](https://docs.rs/gpui/0.2.2/gpui/enum.DefiniteLength.html)A non-auto length that can be defined in pixels, rems, or percent of parent.[DispatchPhase](https://docs.rs/gpui/0.2.2/gpui/enum.DispatchPhase.html)Represents the two different phases when dispatching events.[Display](https://docs.rs/gpui/0.2.2/gpui/enum.Display.html)Sets the layout used for the children of this node[ElementId](https://docs.rs/gpui/0.2.2/gpui/enum.ElementId.html)An identifier for an [`Element`](https://docs.rs/gpui/0.2.2/gpui/trait.Element.html).[FileDropEvent](https://docs.rs/gpui/0.2.2/gpui/enum.FileDropEvent.html)A file drop event from the platform, generated when files are dragged and dropped onto the window.[Fill](https://docs.rs/gpui/0.2.2/gpui/enum.Fill.html)The kinds of fill that can be applied to a shape.[FillRule](https://docs.rs/gpui/0.2.2/gpui/enum.FillRule.html)The fill rule defines how to determine what is inside and what is outside of the shape.[FlexDirection](https://docs.rs/gpui/0.2.2/gpui/enum.FlexDirection.html)The direction of the flexbox layout main axis.[FlexWrap](https://docs.rs/gpui/0.2.2/gpui/enum.FlexWrap.html)Controls whether flex items are forced onto one line or can wrap onto multiple lines.[FontStyle](https://docs.rs/gpui/0.2.2/gpui/enum.FontStyle.html)Allows italic or oblique faces to be selected.[GridPlacement](https://docs.rs/gpui/0.2.2/gpui/enum.GridPlacement.html)The placement of an item within a grid layout’s column or row.[HitboxBehavior](https://docs.rs/gpui/0.2.2/gpui/enum.HitboxBehavior.html)How the hitbox affects mouse behavior.[ImageAssetLoader](https://docs.rs/gpui/0.2.2/gpui/enum.ImageAssetLoader.html)An image loader for the GPUI asset system[ImageCacheError](https://docs.rs/gpui/0.2.2/gpui/enum.ImageCacheError.html)An error that can occur when interacting with the image cache.[ImageCacheItem](https://docs.rs/gpui/0.2.2/gpui/enum.ImageCacheItem.html)An image cache item[ImageFormat](https://docs.rs/gpui/0.2.2/gpui/enum.ImageFormat.html)One of the editor’s supported image formats (e.g. PNG, JPEG) - used when dealing with images in the clipboard[ImageSource](https://docs.rs/gpui/0.2.2/gpui/enum.ImageSource.html)A source of image content.[KeyBindingContextPredicate](https://docs.rs/gpui/0.2.2/gpui/enum.KeyBindingContextPredicate.html)A datastructure for resolving whether an action should be dispatched
Representing a small language for describing which contexts correspond
to which actions.[KeyboardButton](https://docs.rs/gpui/0.2.2/gpui/enum.KeyboardButton.html)An enum representing the keyboard button that was pressed for a click event.[Length](https://docs.rs/gpui/0.2.2/gpui/enum.Length.html)A length that can be defined in pixels, rems, percent of parent, or auto.[LineFragment](https://docs.rs/gpui/0.2.2/gpui/enum.LineFragment.html)A fragment of a line that can be wrapped.[ListAlignment](https://docs.rs/gpui/0.2.2/gpui/enum.ListAlignment.html)Whether the list is scrolling from top to bottom or bottom to top.[ListHorizontalSizingBehavior](https://docs.rs/gpui/0.2.2/gpui/enum.ListHorizontalSizingBehavior.html)The horizontal sizing behavior to apply during layout.[ListMeasuringBehavior](https://docs.rs/gpui/0.2.2/gpui/enum.ListMeasuringBehavior.html)The measuring behavior to apply during layout.[ListSizingBehavior](https://docs.rs/gpui/0.2.2/gpui/enum.ListSizingBehavior.html)The sizing behavior to apply during layout.[MenuItem](https://docs.rs/gpui/0.2.2/gpui/enum.MenuItem.html)The different kinds of items that can be in a menu[MouseButton](https://docs.rs/gpui/0.2.2/gpui/enum.MouseButton.html)An enum representing the mouse button that was pressed.[NavigationDirection](https://docs.rs/gpui/0.2.2/gpui/enum.NavigationDirection.html)A navigation direction, such as back or forward.[ObjectFit](https://docs.rs/gpui/0.2.2/gpui/enum.ObjectFit.html)How to fit the image into the bounds of the element.[OsAction](https://docs.rs/gpui/0.2.2/gpui/enum.OsAction.html)OS actions are actions that are recognized by the operating system
This allows the operating system to provide specialized behavior for
these actions[Overflow](https://docs.rs/gpui/0.2.2/gpui/enum.Overflow.html)How children overflowing their container should affect layout[OwnedMenuItem](https://docs.rs/gpui/0.2.2/gpui/enum.OwnedMenuItem.html)The different kinds of items that can be in a menu[PathStyle](https://docs.rs/gpui/0.2.2/gpui/enum.PathStyle.html)Style of the PathBuilder[PlatformInput](https://docs.rs/gpui/0.2.2/gpui/enum.PlatformInput.html)An enum corresponding to all kinds of platform input events.[Position](https://docs.rs/gpui/0.2.2/gpui/enum.Position.html)The positioning strategy for this item.[PromptButton](https://docs.rs/gpui/0.2.2/gpui/enum.PromptButton.html)Prompt Button[PromptLevel](https://docs.rs/gpui/0.2.2/gpui/enum.PromptLevel.html)What kind of prompt styling to show[ResizeEdge](https://docs.rs/gpui/0.2.2/gpui/enum.ResizeEdge.html)Which part of the window to resize[Resource](https://docs.rs/gpui/0.2.2/gpui/enum.Resource.html)An enum representing[ScrollDelta](https://docs.rs/gpui/0.2.2/gpui/enum.ScrollDelta.html)The scroll delta for a scroll wheel event.[ScrollStrategy](https://docs.rs/gpui/0.2.2/gpui/enum.ScrollStrategy.html)Where to place the element scrolled to.[SurfaceSource](https://docs.rs/gpui/0.2.2/gpui/enum.SurfaceSource.html)A source of a surface’s content.[SystemMenuType](https://docs.rs/gpui/0.2.2/gpui/enum.SystemMenuType.html)The type of system menu[TextAlign](https://docs.rs/gpui/0.2.2/gpui/enum.TextAlign.html)How to align text within the element[TextOverflow](https://docs.rs/gpui/0.2.2/gpui/enum.TextOverflow.html)How to truncate text that overflows the width of the element[TouchPhase](https://docs.rs/gpui/0.2.2/gpui/enum.TouchPhase.html)The phase of a touch motion event.
Based on the winit enum of the same name.[Visibility](https://docs.rs/gpui/0.2.2/gpui/enum.Visibility.html)The value of the visibility property, similar to the CSS property `visibility`[WhiteSpace](https://docs.rs/gpui/0.2.2/gpui/enum.WhiteSpace.html)How to handle whitespace in text[WindowAppearance](https://docs.rs/gpui/0.2.2/gpui/enum.WindowAppearance.html)The appearance of the window, as defined by the operating system.[WindowBackgroundAppearance](https://docs.rs/gpui/0.2.2/gpui/enum.WindowBackgroundAppearance.html)The appearance of the background of the window itself, when there is
no content or the content is transparent.[WindowBounds](https://docs.rs/gpui/0.2.2/gpui/enum.WindowBounds.html)Represents the status of how a window should be opened.[WindowControlArea](https://docs.rs/gpui/0.2.2/gpui/enum.WindowControlArea.html)A type of window control area that corresponds to the platform window.[WindowDecorations](https://docs.rs/gpui/0.2.2/gpui/enum.WindowDecorations.html)A type to describe the appearance of a window[WindowKind](https://docs.rs/gpui/0.2.2/gpui/enum.WindowKind.html)The kind of window to create[KEYSTROKE\_PARSE\_EXPECTED\_MESSAGE](https://docs.rs/gpui/0.2.2/gpui/constant.KEYSTROKE_PARSE_EXPECTED_MESSAGE.html)Sentence explaining what keystroke parser expects, starting with “Expected …”[LOADING\_DELAY](https://docs.rs/gpui/0.2.2/gpui/constant.LOADING_DELAY.html)The delay before showing the loading state.[SHUTDOWN\_TIMEOUT](https://docs.rs/gpui/0.2.2/gpui/constant.SHUTDOWN_TIMEOUT.html)The duration for which futures returned from [Context::on\_app\_quit](https://docs.rs/gpui/0.2.2/gpui/struct.Context.html#method.on_app_quit) can run before the application fully quits.[Action](https://docs.rs/gpui/0.2.2/gpui/trait.Action.html)Actions are used to implement keyboard-driven UI. When you declare an action, you can bind keys
to the action in the keymap and listeners for that action in the element tree.[Along](https://docs.rs/gpui/0.2.2/gpui/trait.Along.html)A trait for accessing the given unit along a certain axis.[AnimationExt](https://docs.rs/gpui/0.2.2/gpui/trait.AnimationExt.html)An extension trait for adding the animation wrapper to both Elements and Components[AppContext](https://docs.rs/gpui/0.2.2/gpui/trait.AppContext.html)The context trait, allows the different contexts in GPUI to be used
interchangeably for certain operations.[AsKeystroke](https://docs.rs/gpui/0.2.2/gpui/trait.AsKeystroke.html)This is a helper trait so that we can simplify the implementation of some functions[Asset](https://docs.rs/gpui/0.2.2/gpui/trait.Asset.html)A trait for asynchronous asset loading.[AssetSource](https://docs.rs/gpui/0.2.2/gpui/trait.AssetSource.html)A source of assets for this app to use.[BorrowAppContext](https://docs.rs/gpui/0.2.2/gpui/trait.BorrowAppContext.html)A helper trait for auto-implementing certain methods on contexts that
can be used interchangeably.[Element](https://docs.rs/gpui/0.2.2/gpui/trait.Element.html)Implemented by types that participate in laying out and painting the contents of a window.
Elements form a tree and are laid out according to web-based layout rules, as implemented by Taffy.
You can create custom elements by implementing this trait, see the module-level documentation
for more details.[EntityInputHandler](https://docs.rs/gpui/0.2.2/gpui/trait.EntityInputHandler.html)Implement this trait to allow views to handle textual input when implementing an editor, field, etc.[EventEmitter](https://docs.rs/gpui/0.2.2/gpui/trait.EventEmitter.html)A trait for tying together the types of a GPUI entity and the events it can
emit.[Flatten](https://docs.rs/gpui/0.2.2/gpui/trait.Flatten.html)A flatten equivalent for anyhow `Result`s.[Focusable](https://docs.rs/gpui/0.2.2/gpui/trait.Focusable.html)Focusable allows users of your view to easily
focus it (using window.focus\_view(cx, view))[FutureExt](https://docs.rs/gpui/0.2.2/gpui/trait.FutureExt.html)Extensions for Future types that provide additional combinators and utilities.[Global](https://docs.rs/gpui/0.2.2/gpui/trait.Global.html)A marker trait for types that can be stored in GPUI’s global state.[Half](https://docs.rs/gpui/0.2.2/gpui/trait.Half.html)Provides a trait for types that can calculate half of their value.[ImageCache](https://docs.rs/gpui/0.2.2/gpui/trait.ImageCache.html)An object that can handle the caching and unloading of images.
Implementations of this trait should ensure that images are removed from all windows when they are no longer needed.[ImageCacheProvider](https://docs.rs/gpui/0.2.2/gpui/trait.ImageCacheProvider.html)An object that can create an ImageCache during the render phase.
See the ImageCache trait for more information.[InputEvent](https://docs.rs/gpui/0.2.2/gpui/trait.InputEvent.html)An event from a platform input source.[InputHandler](https://docs.rs/gpui/0.2.2/gpui/trait.InputHandler.html)Zed’s interface for handling text input from the platform’s IME system
This is currently a 1:1 exposure of the NSTextInputClient API:[InteractiveElement](https://docs.rs/gpui/0.2.2/gpui/trait.InteractiveElement.html)A trait for elements that want to use the standard GPUI event handlers that don’t
require any state.[IntoElement](https://docs.rs/gpui/0.2.2/gpui/trait.IntoElement.html)Implemented by any type that can be converted into an element.[IsEmpty](https://docs.rs/gpui/0.2.2/gpui/trait.IsEmpty.html)[IsZero](https://docs.rs/gpui/0.2.2/gpui/trait.IsZero.html)A trait for checking if a value is zero.[KeyEvent](https://docs.rs/gpui/0.2.2/gpui/trait.KeyEvent.html)A key event from the platform.[ManagedView](https://docs.rs/gpui/0.2.2/gpui/trait.ManagedView.html)ManagedView is a view (like a Modal, Popover, Menu, etc.)
where the lifecycle of the view is handled by another view.[MouseEvent](https://docs.rs/gpui/0.2.2/gpui/trait.MouseEvent.html)A mouse event from the platform.[Negate](https://docs.rs/gpui/0.2.2/gpui/trait.Negate.html)Provides a trait for types that can negate their values.[ParentElement](https://docs.rs/gpui/0.2.2/gpui/trait.ParentElement.html)This is a helper trait to provide a uniform interface for constructing elements that
can accept any number of any kind of child elements[PlatformDisplay](https://docs.rs/gpui/0.2.2/gpui/trait.PlatformDisplay.html)A handle to a platform’s display, e.g. a monitor or laptop screen.[PlatformKeyboardLayout](https://docs.rs/gpui/0.2.2/gpui/trait.PlatformKeyboardLayout.html)A trait for platform-specific keyboard layouts[PlatformKeyboardMapper](https://docs.rs/gpui/0.2.2/gpui/trait.PlatformKeyboardMapper.html)A trait for platform-specific keyboard mappings[Prompt](https://docs.rs/gpui/0.2.2/gpui/trait.Prompt.html)A prompt that can be rendered in the window.[ReadGlobal](https://docs.rs/gpui/0.2.2/gpui/trait.ReadGlobal.html)A trait for reading a global value from the context.[Refineable](https://docs.rs/gpui/0.2.2/gpui/trait.Refineable.html)A trait for types that can be refined with partial updates.[Render](https://docs.rs/gpui/0.2.2/gpui/trait.Render.html)An object that can be drawn to the screen. This is the trait that distinguishes “views” from
other entities. Views are `Entity`’s which `impl Render` and drawn to the screen.[RenderOnce](https://docs.rs/gpui/0.2.2/gpui/trait.RenderOnce.html)You can derive [`IntoElement`](https://docs.rs/gpui/0.2.2/gpui/trait.IntoElement.html) on any type that implements this trait.
It is used to construct reusable `components` out of plain data. Think of
components as a recipe for a certain pattern of elements. RenderOnce allows
you to invoke this pattern, without breaking the fluent builder pattern of
the element APIs.[ScreenCaptureSource](https://docs.rs/gpui/0.2.2/gpui/trait.ScreenCaptureSource.html)A source of on-screen video content that can be captured.[ScreenCaptureStream](https://docs.rs/gpui/0.2.2/gpui/trait.ScreenCaptureStream.html)A video stream captured from a screen.[StatefulInteractiveElement](https://docs.rs/gpui/0.2.2/gpui/trait.StatefulInteractiveElement.html)A trait for elements that want to use the standard GPUI interactivity features
that require state.[Styled](https://docs.rs/gpui/0.2.2/gpui/trait.Styled.html)A trait for elements that can be styled.
Use this to opt-in to a utility CSS-like styling API.[StyledImage](https://docs.rs/gpui/0.2.2/gpui/trait.StyledImage.html)Style an image element.[UniformListDecoration](https://docs.rs/gpui/0.2.2/gpui/trait.UniformListDecoration.html)A decoration for a [`UniformList`](https://docs.rs/gpui/0.2.2/gpui/struct.UniformList.html). This can be used for various things,
such as rendering indent guides, or other visual effects.[UpdateGlobal](https://docs.rs/gpui/0.2.2/gpui/trait.UpdateGlobal.html)A trait for updating a global value in the context.[VisualContext](https://docs.rs/gpui/0.2.2/gpui/trait.VisualContext.html)This trait is used for the different visual contexts in GPUI that
require a window to be present.[anchored](https://docs.rs/gpui/0.2.2/gpui/fn.anchored.html)anchored gives you an element that will avoid overflowing the window bounds.
Its children should have no margin to avoid measurement issues.[auto](https://docs.rs/gpui/0.2.2/gpui/fn.auto.html)Returns a `Length` representing an automatic length.[background\_executor](https://docs.rs/gpui/0.2.2/gpui/fn.background_executor.html)Returns a background executor for the current platform.[black](https://docs.rs/gpui/0.2.2/gpui/fn.black.html)Pure black in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[blue](https://docs.rs/gpui/0.2.2/gpui/fn.blue.html)The color blue in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[bounce](https://docs.rs/gpui/0.2.2/gpui/fn.bounce.html)Apply the given easing function, first in the forward direction and then in the reverse direction[bounds](https://docs.rs/gpui/0.2.2/gpui/fn.bounds.html)Create a bounds with the given origin and size[canvas](https://docs.rs/gpui/0.2.2/gpui/fn.canvas.html)Construct a canvas element with the given paint callback.
Useful for adding short term custom drawing to a view.[combine\_highlights](https://docs.rs/gpui/0.2.2/gpui/fn.combine_highlights.html)Combine and merge the highlights and ranges in the two iterators.[deferred](https://docs.rs/gpui/0.2.2/gpui/fn.deferred.html)Builds a `Deferred` element, which delays the layout and paint of its child.[div](https://docs.rs/gpui/0.2.2/gpui/fn.div.html)Construct a new [`Div`](https://docs.rs/gpui/0.2.2/gpui/struct.Div.html) element[ease\_in\_out](https://docs.rs/gpui/0.2.2/gpui/fn.ease_in_out.html)The quadratic ease-in-out function, which starts and ends slowly but speeds up in the middle[ease\_out\_quint](https://docs.rs/gpui/0.2.2/gpui/fn.ease_out_quint.html)The Quint ease-out function, which starts quickly and decelerates to a stop[fallback\_prompt\_renderer](https://docs.rs/gpui/0.2.2/gpui/fn.fallback_prompt_renderer.html)Use this function in conjunction with [App::set\_prompt\_builder](https://docs.rs/gpui/0.2.2/gpui/struct.App.html#method.set_prompt_builder) to force
GPUI to always use the fallback prompt renderer.[fill](https://docs.rs/gpui/0.2.2/gpui/fn.fill.html)Creates a filled quad with the given bounds and background color.[font](https://docs.rs/gpui/0.2.2/gpui/fn.font.html)Get a [`Font`](https://docs.rs/gpui/0.2.2/gpui/struct.Font.html) for a given name.[generate\_list\_of\_all\_registered\_actions](https://docs.rs/gpui/0.2.2/gpui/fn.generate_list_of_all_registered_actions.html)Generate a list of all the registered actions.
Useful for transforming the list of available actions into a
format suited for static analysis such as in validating keymaps, or
generating documentation.[green](https://docs.rs/gpui/0.2.2/gpui/fn.green.html)The color green in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[guess\_compositor](https://docs.rs/gpui/0.2.2/gpui/fn.guess_compositor.html)Return which compositor we’re guessing we’ll use.
Does not attempt to connect to the given compositor[hash](https://docs.rs/gpui/0.2.2/gpui/fn.hash.html)Use a quick, non-cryptographically secure hash function to get an identifier from data[hsla](https://docs.rs/gpui/0.2.2/gpui/fn.hsla.html)Construct an [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html) object from plain values[image\_cache](https://docs.rs/gpui/0.2.2/gpui/fn.image_cache.html)An image cache element, all its child img elements will use the cache specified by this element.
Note that this could as simple as passing an `Entity\<T: ImageCache\>`[img](https://docs.rs/gpui/0.2.2/gpui/fn.img.html)Create a new image element.[is\_no\_action](https://docs.rs/gpui/0.2.2/gpui/fn.is_no_action.html)Returns whether or not this action represents a removed key binding.[linear](https://docs.rs/gpui/0.2.2/gpui/fn.linear.html)The linear easing function, or delta itself[linear\_color\_stop](https://docs.rs/gpui/0.2.2/gpui/fn.linear_color_stop.html)Creates a new linear color stop.[linear\_gradient](https://docs.rs/gpui/0.2.2/gpui/fn.linear_gradient.html)Creates a LinearGradient background color.[list](https://docs.rs/gpui/0.2.2/gpui/fn.list.html)Construct a new list element[opaque\_grey](https://docs.rs/gpui/0.2.2/gpui/fn.opaque_grey.html)Opaque grey in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html), values will be clamped to the range [0, 1][outline](https://docs.rs/gpui/0.2.2/gpui/fn.outline.html)Creates a rectangle outline with the given bounds, border color, and a 1px border width[pattern\_slash](https://docs.rs/gpui/0.2.2/gpui/fn.pattern_slash.html)Creates a hash pattern background[percentage](https://docs.rs/gpui/0.2.2/gpui/fn.percentage.html)Generate a `Radian` from a percentage of a full circle.[phi](https://docs.rs/gpui/0.2.2/gpui/fn.phi.html)Returns the Golden Ratio, i.e. `\~(1.0 + sqrt(5.0)) / 2.0`.[point](https://docs.rs/gpui/0.2.2/gpui/fn.point.html)Constructs a new `Point\<T\>` with the given x and y coordinates.[pulsating\_between](https://docs.rs/gpui/0.2.2/gpui/fn.pulsating_between.html)A custom easing function for pulsating alpha that slows down as it approaches 0.1[px](https://docs.rs/gpui/0.2.2/gpui/fn.px.html)Constructs a `Pixels` value representing a length in pixels.[quad](https://docs.rs/gpui/0.2.2/gpui/fn.quad.html)Creates a quad with the given parameters.[quadratic](https://docs.rs/gpui/0.2.2/gpui/fn.quadratic.html)The quadratic easing function, delta \* delta[radians](https://docs.rs/gpui/0.2.2/gpui/fn.radians.html)Create a `Radian` from a raw value[red](https://docs.rs/gpui/0.2.2/gpui/fn.red.html)The color red in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[relative](https://docs.rs/gpui/0.2.2/gpui/fn.relative.html)Constructs a `DefiniteLength` representing a relative fraction of a parent size.[rems](https://docs.rs/gpui/0.2.2/gpui/fn.rems.html)Constructs a `Rems` value representing a length in rems.[retain\_all](https://docs.rs/gpui/0.2.2/gpui/fn.retain_all.html)Constructs a retain-all image cache that uses the element state associated with the given ID.[rgb](https://docs.rs/gpui/0.2.2/gpui/fn.rgb.html)Convert an RGB hex color code number to a color type[rgba](https://docs.rs/gpui/0.2.2/gpui/fn.rgba.html)Convert an RGBA hex color code number to [`Rgba`](https://docs.rs/gpui/0.2.2/gpui/struct.Rgba.html)[size](https://docs.rs/gpui/0.2.2/gpui/fn.size.html)Constructs a new `Size\<T\>` with the provided width and height.[solid\_background](https://docs.rs/gpui/0.2.2/gpui/fn.solid_background.html)Creates a solid background color.[surface](https://docs.rs/gpui/0.2.2/gpui/fn.surface.html)Create a new surface element.[svg](https://docs.rs/gpui/0.2.2/gpui/fn.svg.html)Create a new SVG element.[transparent\_black](https://docs.rs/gpui/0.2.2/gpui/fn.transparent_black.html)Transparent black in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[transparent\_white](https://docs.rs/gpui/0.2.2/gpui/fn.transparent_white.html)Transparent white in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[uniform\_list](https://docs.rs/gpui/0.2.2/gpui/fn.uniform_list.html)uniform\_list provides lazy rendering for a set of items that are of uniform height.
When rendered into a container with overflow-y: hidden and a fixed (or max) height,
uniform\_list will only render the visible subset of items.[white](https://docs.rs/gpui/0.2.2/gpui/fn.white.html)Pure white in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[yellow](https://docs.rs/gpui/0.2.2/gpui/fn.yellow.html)The color yellow in [`Hsla`](https://docs.rs/gpui/0.2.2/gpui/struct.Hsla.html)[AlignSelf](https://docs.rs/gpui/0.2.2/gpui/type.AlignSelf.html)Used to control how the specified nodes is aligned.
Overrides the parent Node’s `AlignItems` property.
For Flexbox it controls alignment in the cross axis
For Grid it controls alignment in the block axis[ImageLoadingTask](https://docs.rs/gpui/0.2.2/gpui/type.ImageLoadingTask.html)An image loading task associated with an image cache.[ImgResourceLoader](https://docs.rs/gpui/0.2.2/gpui/type.ImgResourceLoader.html)A type alias to the resource loader that the `img()` element uses.[InspectorRenderer](https://docs.rs/gpui/0.2.2/gpui/type.InspectorRenderer.html)Function set on `App` to render the inspector UI.[JustifyContent](https://docs.rs/gpui/0.2.2/gpui/type.JustifyContent.html)Sets the distribution of space between and around content items
For Flexbox it controls alignment in the main axis
For Grid it controls alignment in the inline axis[JustifyItems](https://docs.rs/gpui/0.2.2/gpui/type.JustifyItems.html)Used to control how child nodes are aligned.
Does not apply to Flexbox, and will be ignored if specified on a flex container
For Grid it controls alignment in the inline axis[JustifySelf](https://docs.rs/gpui/0.2.2/gpui/type.JustifySelf.html)Used to control how the specified nodes is aligned.
Overrides the parent Node’s `JustifyItems` property.
Does not apply to Flexbox, and will be ignored if specified on a flex child
For Grid it controls alignment in the inline axis[Result](https://docs.rs/gpui/0.2.2/gpui/type.Result.html)`Result\<T, Error\>`[Transform](https://docs.rs/gpui/0.2.2/gpui/type.Transform.html)Alias for `euclid::default::Transform2D\<f32\>`[ctor](https://docs.rs/gpui/0.2.2/gpui/attr.ctor.html)[test](https://docs.rs/gpui/0.2.2/gpui/attr.test.html)`#[gpui::test]` can be used to annotate test functions that run with GPUI support.[Action](https://docs.rs/gpui/0.2.2/gpui/derive.Action.html)`Action` derive macro - see the trait documentation for details.[AppContext](https://docs.rs/gpui/0.2.2/gpui/derive.AppContext.html)#[derive(AppContext)] is used to create a context out of anything that holds a `&mut App`
Note that a `#[app]` attribute is required to identify the variable holding the &mut App.[IntoElement](https://docs.rs/gpui/0.2.2/gpui/derive.IntoElement.html)#[derive(IntoElement)] is used to create a Component out of anything that implements
the `RenderOnce` trait.[Refineable](https://docs.rs/gpui/0.2.2/gpui/derive.Refineable.html)[VisualContext](https://docs.rs/gpui/0.2.2/gpui/derive.VisualContext.html)#[derive(VisualContext)] is used to create a visual context out of anything that holds a `&mut Window` and
implements `AppContext`
Note that a `#[app]` and a `#[window]` attribute are required to identify the variables holding the &mut App,
and &mut Window respectively.

<a id="p12"></a>
### ↳ gpui 0.2.2 - Docs.rs
<https://docs.rs/crate/gpui/0.2.2>

## Welcome to GPUI!
GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework
for Rust, designed to support a wide variety of applications.
## Getting Started
GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You'll also need to use the latest version of stable Rust and be on macOS or Linux. Add the following to your `Cargo.toml`:
```toml
gpui = { version = "*" }
```
* [Ownership and data flow](https://docs.rs/crate/gpui/src/_ownership_and_data_flow.rs)
Everything in GPUI starts with an `Application`. You can create one with `Application::new()`, and kick off your application by passing a callback to `Application::run()`. Inside this callback, you can create a new window with `App::open\_window()`, and register your first root view. See [gpui.rs](https://www.gpui.rs/) for a complete example.
### Dependencies
GPUI has various system dependencies that it needs in order to work.
#### macOS
On macOS, GPUI uses Metal for rendering. In order to use Metal, you need to do the following:
* Install [Xcode](https://apps.apple.com/us/app/xcode/id497799835?mt=12) from the macOS App Store, or from the [Apple Developer](https://developer.apple.com/download/all/) website. Note this requires a developer account.
>
> Ensure you launch Xcode after installing, and install the macOS components, which is the default option.
>
* Install [Xcode command line tools](https://developer.apple.com/xcode/resources/)
```bash
xcode-select --install
```
* Ensure that the Xcode command line tools are using your newly installed copy of Xcode:
```bash
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
```
## The Big Picture
GPUI offers three different [registers](https://en.wikipedia.org/wiki/Register_(sociolinguistics)) depending on your needs:
* State management and communication with `Entity`'s. Whenever you need to store application state that communicates between different parts of your application, you'll want to use GPUI's entities. Entities are owned by GPUI and are only accessible through an owned smart pointer similar to an `Rc`. See the `app::context` module for more information.
* High level, declarative UI with views. All UI in GPUI starts with a view. A view is simply an `Entity` that can be rendered, by implementing the `Render` trait. At the start of each frame, GPUI will call this render method on the root view of a given window. Views build a tree of `elements`, lay them out and style them with a tailwind-style API, and then give them to GPUI to turn into pixels. See the `div` element for an all purpose swiss-army knife of rendering.
* Low level, imperative UI with Elements. Elements are the building blocks of UI in GPUI, and they provide a nice wrapper around an imperative API that provides as much flexibility and control as you need. Elements have total control over how they and their child elements are rendered and can be used for making efficient views into large lists, implement custom layouting for a code editor, and anything else you can think of. See the `element` module for more information.
Each of these registers has one or more corresponding contexts that can be accessed from all GPUI services. This context is your main interface to GPUI, and is used extensively throughout the framework.
## Other Resources
In addition to the systems above, GPUI provides a range of smaller services that are useful for building complex applications:
* Actions are user-defined structs that are used for converting keystrokes into logical operations in your UI. Use this for implementing keyboard shortcuts, such as cmd-q. See the `action` module for more information.
* Platform services, such as `quit the app` or `open a URL` are available as methods on the `app::App`.
* An async executor that is integrated with the platform's event loop. See the `executor` module for more information.,
* The `[gpui::test]` macro provides a convenient way to write tests for your GPUI applications. Tests also have their own kind of context, a `TestAppContext` which provides ways of simulating common platform input. See `app::test\_context` and `test` modules for more details.
Currently, the best way to learn about these APIs is to read the Zed source code, ask us about it at a fireside hack, or drop a question in the [Zed Discord](https://zed.dev/community-links). We're working on improving the documentation, creating more examples, and will be publishing more guides to GPUI on our [blog](https://zed.dev/blog).

<a id="p13"></a>
### ↳ gpui 0.2.2 - Docs.rs
<https://docs.rs/crate/gpui/0.2.2/source/>

Zed's GPU-accelerated UI framework
* [ Crate
](#p12)
* [ Source
](#p13)
* [ Builds
](https://docs.rs/crate/gpui/0.2.2/builds)
* [Feature flags
](https://docs.rs/crate/gpui/0.2.2/features)

<a id="p14"></a>
### ↳ anyhow - Rust
<https://docs.rs/anyhow/^1.0.86/>

[Skip to main content](#main-content)
## [Crate anyhow](#)
Expand description
[![github](https://img.shields.io/badge/github-8da0cb?style=for-the-badge&amp;labelColor=555555&amp;logo=github)](https://github.com/dtolnay/anyhow) [![crates-io](https://img.shields.io/badge/crates.io-fc8d62?style=for-the-badge&amp;labelColor=555555&amp;logo=rust)](https://crates.io/crates/anyhow) [![docs-rs](https://img.shields.io/badge/docs.rs-66c2a5?style=for-the-badge&amp;labelColor=555555&amp;logo=docs.rs)](https://docs.rs/anyhow)
This library provides [`anyhow::Error`](https://docs.rs/anyhow/^1.0.86/struct.Error.html), a trait object based error
type for easy idiomatic error handling in Rust applications.
## [§](#details)Details
* Use `Result\<T, anyhow::Error\>`, or equivalently `anyhow::Result\<T\>`, as
the return type of any fallible function.
Within the function, use `?` to easily propagate any error that implements
the [`std::error::Error`](https://doc.rust-lang.org/core/error/trait.Error.html) trait.
```rust
use anyhow::Result;

fn get_cluster_info() -> Result<ClusterMap> {
    let config = std::fs::read_to_string("cluster.json")?;
    let map: ClusterMap = serde_json::from_str(&config)?;
    Ok(map)
}
```
* Attach context to help the person troubleshooting the error understand
where things went wrong. A low-level error like “No such file or
directory” can be annoying to debug without more context about what higher
level step the application was in the middle of.
```rust
use anyhow::{Context, Result};

fn main() -> Result<()> {
    ...
    it.detach().context("Failed to detach the important thing")?;

    let content = std::fs::read(path)
        .with_context(|| format!("Failed to read instrs from {}", path))?;
    ...
}
```
```bash
Error: Failed to read instrs from ./path/to/instrs.json

Caused by:
    No such file or directory (os error 2)
```
* Downcasting is supported and can be by value, by shared reference, or by
mutable reference as needed.
```rust
// If the error was caused by redaction, then return a
// tombstone instead of the content.
match root_cause.downcast_ref::<DataStoreError>() {
    Some(DataStoreError::Censored(_)) => Ok(Poll::Ready(REDACTED_CONTENT)),
    None => Err(error),
}
```
* If using Rust ≥ 1.65, a backtrace is captured and printed with the
error if the underlying error type does not already provide its own. In
order to see backtraces, they must be enabled through the environment
variables described in [`std::backtrace`](https://doc.rust-lang.org/std/backtrace/index.html#environment-variables):
* If you want panics and errors to both have backtraces, set
`RUST\_BACKTRACE=1`;
* If you want only errors to have backtraces, set `RUST\_LIB\_BACKTRACE=1`;
* If you want only panics to have backtraces, set `RUST\_BACKTRACE=1` and
`RUST\_LIB\_BACKTRACE=0`.
* Anyhow works with any error type that has an impl of `std::error::Error`,
including ones defined in your crate. We do not bundle a `derive(Error)`
macro but you can write the impls yourself or use a standalone macro like
[thiserror](https://github.com/dtolnay/thiserror).
```rust
use thiserror::Error;

#[derive(Error, Debug)]
pub enum FormatError {
    #[error("Invalid header (expected {expected:?}, got {found:?})")]
    InvalidHeader {
        expected: String,
        found: String,
    },
    #[error("Missing attribute: {0}")]
    MissingAttribute(String),
}
```
* One-off error messages can be constructed using the `anyhow!` macro, which
supports string interpolation and produces an `anyhow::Error`.
```rust
return Err(anyhow!("Missing attribute: {}", missing));
```
A `bail!` macro is provided as a shorthand for the same early return.
```rust
bail!("Missing attribute: {}", missing);
```
## [§](#no-std-support)No-std support
In no\_std mode, almost all of the same API is available and works the same
way. To depend on Anyhow in no\_std mode, disable our default enabled “std”
feature in Cargo.toml. A global allocator is required.
```toml
[dependencies]
anyhow = { version = "1.0", default-features = false }
```
With versions of Rust older than 1.81, no\_std mode may require an additional
`.map\_err(Error::msg)` when working with a non-Anyhow error type inside a
function that returns Anyhow’s error type, as the trait that `?`-based error
conversions are defined by is only available in std in those old versions.
`pub use [anyhow](https://docs.rs/anyhow/^1.0.86/macro.anyhow.html) as format\_err;`[anyhow](https://docs.rs/anyhow/^1.0.86/macro.anyhow.html)Construct an ad-hoc error from a string or existing non-`anyhow` error
value.[bail](https://docs.rs/anyhow/^1.0.86/macro.bail.html)Return early with an error.[ensure](https://docs.rs/anyhow/^1.0.86/macro.ensure.html)Return early with an error if a condition is not satisfied.[Chain](https://docs.rs/anyhow/^1.0.86/struct.Chain.html)Iterator of a chain of source errors.[Error](https://docs.rs/anyhow/^1.0.86/struct.Error.html)The `Error` type, a wrapper around a dynamic error type.[Context](https://docs.rs/anyhow/^1.0.86/trait.Context.html)Provides the `context` method for `Result`.[Ok](https://docs.rs/anyhow/^1.0.86/fn.Ok.html)Equivalent to `Ok::\<\_, anyhow::Error\>(value)`.[Result](https://docs.rs/anyhow/^1.0.86/type.Result.html)`Result\<T, Error\>`

<a id="p15"></a>
### ↳ async_task - Rust
<https://docs.rs/async-task/^4.7/>

Expand description
Task abstraction for building executors.
To spawn a future onto an executor, we first need to allocate it on the heap and keep some
state attached to it. The state indicates whether the future is ready for polling, waiting to
be woken up, or completed. Such a stateful future is called a *task*.
All executors have a queue that holds scheduled tasks:
```rust
let (sender, receiver) = flume::unbounded();
```
A task is created using either [`spawn()`](https://docs.rs/async-task/^4.7/fn.spawn.html), [`spawn\_local()`](https://docs.rs/async-task/^4.7/fn.spawn_local.html), or [`spawn\_unchecked()`](https://docs.rs/async-task/^4.7/fn.spawn_unchecked.html) which
return a [`Runnable`](https://docs.rs/async-task/^4.7/struct.Runnable.html) and a [`Task`](https://docs.rs/async-task/^4.7/struct.Task.html):
```rust
// A future that will be spawned.
let future = async { 1 + 2 };

// A function that schedules the task when it gets woken up.
let schedule = move |runnable| sender.send(runnable).unwrap();

// Construct a task.
let (runnable, task) = async_task::spawn(future, schedule);

// Push the task into the queue by invoking its schedule function.
runnable.schedule();
```
The [`Runnable`](https://docs.rs/async-task/^4.7/struct.Runnable.html) is used to poll the task’s future, and the [`Task`](https://docs.rs/async-task/^4.7/struct.Task.html) is used to await its
output.
Finally, we need a loop that takes scheduled tasks from the queue and runs them:
```rust
for runnable in receiver {
    runnable.run();
}
```
Method [`run()`](https://docs.rs/async-task/^4.7/struct.Runnable.html#method.run) polls the task’s future once. Then, the [`Runnable`](https://docs.rs/async-task/^4.7/struct.Runnable.html)
vanishes and only reappears when its [`Waker`](https://doc.rust-lang.org/nightly/core/task/wake/struct.Waker.html) wakes the task, thus
scheduling it to be run again.
[Builder](https://docs.rs/async-task/^4.7/struct.Builder.html)A builder that creates a new task.[FallibleTask](https://docs.rs/async-task/^4.7/struct.FallibleTask.html)A spawned task with a fallible response.[Runnable](https://docs.rs/async-task/^4.7/struct.Runnable.html)A handle to a runnable task.[ScheduleInfo](https://docs.rs/async-task/^4.7/struct.ScheduleInfo.html)Extra scheduling information that can be passed to the scheduling function.[Task](https://docs.rs/async-task/^4.7/struct.Task.html)A spawned task.[WithInfo](https://docs.rs/async-task/^4.7/struct.WithInfo.html)Pass a scheduling function with more scheduling information - a.k.a.
[`ScheduleInfo`](https://docs.rs/async-task/^4.7/struct.ScheduleInfo.html).[Schedule](https://docs.rs/async-task/^4.7/trait.Schedule.html)The trait for scheduling functions.[spawn](https://docs.rs/async-task/^4.7/fn.spawn.html)Creates a new task.[spawn\_local](https://docs.rs/async-task/^4.7/fn.spawn_local.html)Creates a new thread-local task.[spawn\_unchecked](https://docs.rs/async-task/^4.7/fn.spawn_unchecked.html)⚠Creates a new task without [`Send`](https://doc.rust-lang.org/nightly/core/marker/trait.Send.html), [`Sync`](https://doc.rust-lang.org/nightly/core/marker/trait.Sync.html), and `'static` bounds.

<a id="p16"></a>
### ↳ backtrace - Rust
<https://docs.rs/backtrace/^0.3/>

Expand description
A library for acquiring a backtrace at runtime
This library is meant to supplement the `RUST\_BACKTRACE=1` support of the
standard library by allowing an acquisition of a backtrace at runtime
programmatically. The backtraces generated by this library do not need to be
parsed, for example, and expose the functionality of multiple backend
implementations.
## [§](#usage)Usage
First, add this to your Cargo.toml
```toml
[dependencies]
backtrace = "0.3"
```
Next:
```rust
backtrace::trace(|frame| {
    let ip = frame.ip();
    let symbol_address = frame.symbol_address();

    // Resolve this instruction pointer to a symbol name
    backtrace::resolve_frame(frame, |symbol| {
        if let Some(name) = symbol.name() {
            // ...
        }
        if let Some(filename) = symbol.filename() {
            // ...
        }
    });

    true // keep going to the next frame
});
```
## [§](#backtrace-accuracy)Backtrace accuracy
This crate implements best-effort attempts to get the native backtrace. This
is not always guaranteed to work, and some platforms don’t return any
backtrace at all. If your application requires accurate backtraces then it’s
recommended to closely evaluate this crate to see whether it’s suitable
for your use case on your target platforms.
Even on supported platforms, there’s a number of reasons that backtraces may
be less-than-accurate, including but not limited to:
* Unwind information may not be available. This crate primarily implements
backtraces by unwinding the stack, but not all functions may have
unwinding information (e.g. DWARF unwinding information).
* Rust code may be compiled without unwinding information for some
functions. This can also happen for Rust code compiled with
`-Cpanic=abort`. You can remedy this, however, with
`-Cforce-unwind-tables` as a compiler option.
* Unwind information may be inaccurate or corrupt. In the worst case
inaccurate unwind information can lead this library to segfault. In the
best case inaccurate information will result in a truncated stack trace.
* Backtraces may not report filenames/line numbers correctly due to missing
or corrupt debug information. This won’t lead to segfaults unlike corrupt
unwinding information, but missing or malformed debug information will
mean that filenames and line numbers will not be available. This may be
because debug information wasn’t generated by the compiler, or it’s just
missing on the filesystem.
* Not all platforms are supported. For example there’s no way to get a
backtrace on WebAssembly at the moment.
* Crate features may be disabled. Currently this crate supports using Gimli
libbacktrace on non-Windows platforms for reading debuginfo for
backtraces. If both crate features are disabled, however, then these
platforms will generate a backtrace but be unable to generate symbols for
it.
In most standard workflows for most standard platforms you generally don’t
need to worry about these caveats. We’ll try to fix ones where we can over
time, but otherwise it’s important to be aware of the limitations of
unwinding-based backtraces!
[Backtrace](https://docs.rs/backtrace/^0.3/struct.Backtrace.html)Representation of an owned and self-contained backtrace.[BacktraceFmt](https://docs.rs/backtrace/^0.3/struct.BacktraceFmt.html)A formatter for backtraces.[BacktraceFrame](https://docs.rs/backtrace/^0.3/struct.BacktraceFrame.html)Captured version of a frame in a backtrace.[BacktraceFrameFmt](https://docs.rs/backtrace/^0.3/struct.BacktraceFrameFmt.html)A formatter for just one frame of a backtrace.[BacktraceSymbol](https://docs.rs/backtrace/^0.3/struct.BacktraceSymbol.html)Captured version of a symbol in a backtrace.[Frame](https://docs.rs/backtrace/^0.3/struct.Frame.html)A trait representing one frame of a backtrace, yielded to the `trace`
function of this crate.[Symbol](https://docs.rs/backtrace/^0.3/struct.Symbol.html)A trait representing the resolution of a symbol in a file.[SymbolName](https://docs.rs/backtrace/^0.3/struct.SymbolName.html)A wrapper around a symbol name to provide ergonomic accessors to the
demangled name, the raw bytes, the raw string, etc.[BytesOrWideString](https://docs.rs/backtrace/^0.3/enum.BytesOrWideString.html)A platform independent representation of a string. When working with `std`
enabled it is recommended to the convenience methods for providing
conversions to `std` types.[PrintFmt](https://docs.rs/backtrace/^0.3/enum.PrintFmt.html)The styles of printing that we can print[clear\_symbol\_cache](https://docs.rs/backtrace/^0.3/fn.clear_symbol_cache.html)Attempt to reclaim that cached memory used to symbolicate addresses.[resolve](https://docs.rs/backtrace/^0.3/fn.resolve.html)Resolve an address to a symbol, passing the symbol to the specified
closure.[resolve\_frame](https://docs.rs/backtrace/^0.3/fn.resolve_frame.html)Resolve a previously captured frame to a symbol, passing the symbol to the
specified closure.[resolve\_frame\_unsynchronized](https://docs.rs/backtrace/^0.3/fn.resolve_frame_unsynchronized.html)⚠Same as `resolve\_frame`, only unsafe as it’s unsynchronized.[resolve\_unsynchronized](https://docs.rs/backtrace/^0.3/fn.resolve_unsynchronized.html)⚠Same as `resolve`, only unsafe as it’s unsynchronized.[trace](https://docs.rs/backtrace/^0.3/fn.trace.html)Inspects the current call-stack, passing all active frames into the closure
provided to calculate a stack trace.[trace\_unsynchronized](https://docs.rs/backtrace/^0.3/fn.trace_unsynchronized.html)⚠Same as `trace`, only unsafe as it’s unsynchronized.

<a id="p17"></a>
### ↳ blade_graphics - Rust
<https://docs.rs/blade-graphics/^0.7.0/>

## Crate blade\_graphics
[Source](https://docs.rs/blade-graphics/src/blade_graphics/lib.rs.html#1-1194)
## Modules[§](#modules)
[derive](https://docs.rs/blade-graphics/^0.7.0/derive/index.html)[limits](https://docs.rs/blade-graphics/^0.7.0/limits/index.html)[traits](https://docs.rs/blade-graphics/^0.7.0/traits/index.html)[util](https://docs.rs/blade-graphics/^0.7.0/util/index.html)## Structs[§](#structs)
[AccelerationStructure](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructure.html)[AccelerationStructureCommandEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructureCommandEncoder.html)[AccelerationStructureDesc](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructureDesc.html)[AccelerationStructureInstance](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructureInstance.html)[AccelerationStructureMesh](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructureMesh.html)[AccelerationStructureSizes](https://docs.rs/blade-graphics/^0.7.0/struct.AccelerationStructureSizes.html)[BlendComponent](https://docs.rs/blade-graphics/^0.7.0/struct.BlendComponent.html)Describes a blend component of a [`BlendState`](https://docs.rs/blade-graphics/^0.7.0/struct.BlendState.html).[BlendState](https://docs.rs/blade-graphics/^0.7.0/struct.BlendState.html)Describe the blend state of a render pipeline,
within [`ColorTargetState`](https://docs.rs/blade-graphics/^0.7.0/struct.ColorTargetState.html).[Buffer](https://docs.rs/blade-graphics/^0.7.0/struct.Buffer.html)[BufferDesc](https://docs.rs/blade-graphics/^0.7.0/struct.BufferDesc.html)[BufferPiece](https://docs.rs/blade-graphics/^0.7.0/struct.BufferPiece.html)[Capabilities](https://docs.rs/blade-graphics/^0.7.0/struct.Capabilities.html)[ColorTargetState](https://docs.rs/blade-graphics/^0.7.0/struct.ColorTargetState.html)Describes the color state of a render pipeline.[ColorWrites](https://docs.rs/blade-graphics/^0.7.0/struct.ColorWrites.html)Color write mask. Disabled color channels will not be written to.[CommandEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.CommandEncoder.html)[CommandEncoderDesc](https://docs.rs/blade-graphics/^0.7.0/struct.CommandEncoderDesc.html)[ComputeCommandEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.ComputeCommandEncoder.html)[ComputePipeline](https://docs.rs/blade-graphics/^0.7.0/struct.ComputePipeline.html)[ComputePipelineDesc](https://docs.rs/blade-graphics/^0.7.0/struct.ComputePipelineDesc.html)[Context](https://docs.rs/blade-graphics/^0.7.0/struct.Context.html)[ContextDesc](https://docs.rs/blade-graphics/^0.7.0/struct.ContextDesc.html)[DepthBiasState](https://docs.rs/blade-graphics/^0.7.0/struct.DepthBiasState.html)[DepthStencilState](https://docs.rs/blade-graphics/^0.7.0/struct.DepthStencilState.html)Describes the depth/stencil state in a render pipeline.[DeviceInformation](https://docs.rs/blade-graphics/^0.7.0/struct.DeviceInformation.html)[Extent](https://docs.rs/blade-graphics/^0.7.0/struct.Extent.html)[Frame](https://docs.rs/blade-graphics/^0.7.0/struct.Frame.html)[MultisampleState](https://docs.rs/blade-graphics/^0.7.0/struct.MultisampleState.html)[PipelineContext](https://docs.rs/blade-graphics/^0.7.0/struct.PipelineContext.html)[PipelineEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.PipelineEncoder.html)[PrimitiveState](https://docs.rs/blade-graphics/^0.7.0/struct.PrimitiveState.html)[RenderCommandEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.RenderCommandEncoder.html)[RenderPipeline](https://docs.rs/blade-graphics/^0.7.0/struct.RenderPipeline.html)[RenderPipelineDesc](https://docs.rs/blade-graphics/^0.7.0/struct.RenderPipelineDesc.html)[RenderTarget](https://docs.rs/blade-graphics/^0.7.0/struct.RenderTarget.html)[RenderTargetSet](https://docs.rs/blade-graphics/^0.7.0/struct.RenderTargetSet.html)[ResourceArray](https://docs.rs/blade-graphics/^0.7.0/struct.ResourceArray.html)An array of resources to be used with shader bindings.
The generic argument tells the maximum number of resources.[Sampler](https://docs.rs/blade-graphics/^0.7.0/struct.Sampler.html)[SamplerDesc](https://docs.rs/blade-graphics/^0.7.0/struct.SamplerDesc.html)[ScissorRect](https://docs.rs/blade-graphics/^0.7.0/struct.ScissorRect.html)[Shader](https://docs.rs/blade-graphics/^0.7.0/struct.Shader.html)[ShaderDataLayout](https://docs.rs/blade-graphics/^0.7.0/struct.ShaderDataLayout.html)[ShaderDesc](https://docs.rs/blade-graphics/^0.7.0/struct.ShaderDesc.html)[ShaderFunction](https://docs.rs/blade-graphics/^0.7.0/struct.ShaderFunction.html)[ShaderVisibility](https://docs.rs/blade-graphics/^0.7.0/struct.ShaderVisibility.html)[StencilFaceState](https://docs.rs/blade-graphics/^0.7.0/struct.StencilFaceState.html)Describes stencil state in a render pipeline.[StencilState](https://docs.rs/blade-graphics/^0.7.0/struct.StencilState.html)State of the stencil operation (fixed-pipeline stage).[StorageAccess](https://docs.rs/blade-graphics/^0.7.0/struct.StorageAccess.html)Flags describing an image.[Surface](https://docs.rs/blade-graphics/^0.7.0/struct.Surface.html)[SurfaceConfig](https://docs.rs/blade-graphics/^0.7.0/struct.SurfaceConfig.html)[SurfaceInfo](https://docs.rs/blade-graphics/^0.7.0/struct.SurfaceInfo.html)[SyncPoint](https://docs.rs/blade-graphics/^0.7.0/struct.SyncPoint.html)[TexelAspects](https://docs.rs/blade-graphics/^0.7.0/struct.TexelAspects.html)[TexelBlockInfo](https://docs.rs/blade-graphics/^0.7.0/struct.TexelBlockInfo.html)[Texture](https://docs.rs/blade-graphics/^0.7.0/struct.Texture.html)[TextureDesc](https://docs.rs/blade-graphics/^0.7.0/struct.TextureDesc.html)[TexturePiece](https://docs.rs/blade-graphics/^0.7.0/struct.TexturePiece.html)[TextureSubresources](https://docs.rs/blade-graphics/^0.7.0/struct.TextureSubresources.html)[TextureUsage](https://docs.rs/blade-graphics/^0.7.0/struct.TextureUsage.html)[TextureView](https://docs.rs/blade-graphics/^0.7.0/struct.TextureView.html)[TextureViewDesc](https://docs.rs/blade-graphics/^0.7.0/struct.TextureViewDesc.html)[TransferCommandEncoder](https://docs.rs/blade-graphics/^0.7.0/struct.TransferCommandEncoder.html)[VertexAttribute](https://docs.rs/blade-graphics/^0.7.0/struct.VertexAttribute.html)[VertexFetchState](https://docs.rs/blade-graphics/^0.7.0/struct.VertexFetchState.html)[VertexLayout](https://docs.rs/blade-graphics/^0.7.0/struct.VertexLayout.html)[Viewport](https://docs.rs/blade-graphics/^0.7.0/struct.Viewport.html)## Enums[§](#enums)
[AccelerationStructureType](https://docs.rs/blade-graphics/^0.7.0/enum.AccelerationStructureType.html)[AddressMode](https://docs.rs/blade-graphics/^0.7.0/enum.AddressMode.html)How edges should be handled in texture addressing.[AlphaMode](https://docs.rs/blade-graphics/^0.7.0/enum.AlphaMode.html)[BlendFactor](https://docs.rs/blade-graphics/^0.7.0/enum.BlendFactor.html)Alpha blend factor.[BlendOperation](https://docs.rs/blade-graphics/^0.7.0/enum.BlendOperation.html)Alpha blend operation.[ColorSpace](https://docs.rs/blade-graphics/^0.7.0/enum.ColorSpace.html)[CommandType](https://docs.rs/blade-graphics/^0.7.0/enum.CommandType.html)[CompareFunction](https://docs.rs/blade-graphics/^0.7.0/enum.CompareFunction.html)Comparison function used for depth and stencil operations.[DisplaySync](https://docs.rs/blade-graphics/^0.7.0/enum.DisplaySync.html)Mechanism used to acquire frames and display them on screen.[ExternalMemorySource](https://docs.rs/blade-graphics/^0.7.0/enum.ExternalMemorySource.html)If the source contains None it will export it otherwise it will import the value in Some[Face](https://docs.rs/blade-graphics/^0.7.0/enum.Face.html)Face of a vertex.[FilterMode](https://docs.rs/blade-graphics/^0.7.0/enum.FilterMode.html)Texel mixing mode when sampling between texels.[FinishOp](https://docs.rs/blade-graphics/^0.7.0/enum.FinishOp.html)[FrontFace](https://docs.rs/blade-graphics/^0.7.0/enum.FrontFace.html)Vertex winding order which classifies the “front” face of a triangle.[IndexType](https://docs.rs/blade-graphics/^0.7.0/enum.IndexType.html)[InitOp](https://docs.rs/blade-graphics/^0.7.0/enum.InitOp.html)[Memory](https://docs.rs/blade-graphics/^0.7.0/enum.Memory.html)[NotSupportedError](https://docs.rs/blade-graphics/^0.7.0/enum.NotSupportedError.html)[PlatformError](https://docs.rs/blade-graphics/^0.7.0/enum.PlatformError.html)[PrimitiveTopology](https://docs.rs/blade-graphics/^0.7.0/enum.PrimitiveTopology.html)Primitive type the input mesh is composed of.[ShaderBinding](https://docs.rs/blade-graphics/^0.7.0/enum.ShaderBinding.html)[StencilOperation](https://docs.rs/blade-graphics/^0.7.0/enum.StencilOperation.html)Operation to perform on the stencil value.[TextureColor](https://docs.rs/blade-graphics/^0.7.0/enum.TextureColor.html)[TextureDimension](https://docs.rs/blade-graphics/^0.7.0/enum.TextureDimension.html)Dimensionality of a texture.[TextureFormat](https://docs.rs/blade-graphics/^0.7.0/enum.TextureFormat.html)[VectorSize](https://docs.rs/blade-graphics/^0.7.0/enum.VectorSize.html)Number of components in a vector.[VertexFormat](https://docs.rs/blade-graphics/^0.7.0/enum.VertexFormat.html)[ViewDimension](https://docs.rs/blade-graphics/^0.7.0/enum.ViewDimension.html)## Constants[§](#constants)
[IDENTITY\_TRANSFORM](https://docs.rs/blade-graphics/^0.7.0/constant.IDENTITY_TRANSFORM.html)## Traits[§](#traits)
[ShaderBindable](https://docs.rs/blade-graphics/^0.7.0/trait.ShaderBindable.html)[ShaderData](https://docs.rs/blade-graphics/^0.7.0/trait.ShaderData.html)[Vertex](https://docs.rs/blade-graphics/^0.7.0/trait.Vertex.html)## Type Aliases[§](#types)
[BufferArray](https://docs.rs/blade-graphics/^0.7.0/type.BufferArray.html)[PipelineConstants](https://docs.rs/blade-graphics/^0.7.0/type.PipelineConstants.html)Specifies the values of pipeline-overridable constants in the shader module.[ResourceIndex](https://docs.rs/blade-graphics/^0.7.0/type.ResourceIndex.html)[TextureArray](https://docs.rs/blade-graphics/^0.7.0/type.TextureArray.html)[Timings](https://docs.rs/blade-graphics/^0.7.0/type.Timings.html)[Transform](https://docs.rs/blade-graphics/^0.7.0/type.Transform.html)

<a id="p18"></a>
### ↳ blade_macros - Rust
<https://docs.rs/blade-macros/^0.3.0/>

[Skip to main content](#main-content)
## [Crate blade\_macros](#)
## Crate blade\_macros
[Source](https://docs.rs/blade-macros/src/blade_macros/lib.rs.html#1-109)
## Derive Macros[§](#derives)
[AsPrimitive](https://docs.rs/blade-macros/^0.3.0/derive.AsPrimitive.html)Derive the `Into\<primitive\>` trait for an enum[Flat](https://docs.rs/blade-macros/^0.3.0/derive.Flat.html)Derive the `Flat` for a type.[ShaderData](https://docs.rs/blade-macros/^0.3.0/derive.ShaderData.html)Derive the `ShaderData` trait for a struct[Vertex](https://docs.rs/blade-macros/^0.3.0/derive.Vertex.html)Derive the `Vertex` trait for a struct.

<a id="p19"></a>
## ↳ gpui 0.2.2 - Docs.rs
<https://docs.rs/crate/gpui/latest>

## Welcome to GPUI!
GPUI is a hybrid immediate and retained mode, GPU accelerated, UI framework
for Rust, designed to support a wide variety of applications.
## Getting Started
GPUI is still in active development as we work on the Zed code editor, and is still pre-1.0. There will often be breaking changes between versions. You'll also need to use the latest version of stable Rust and be on macOS or Linux. Add the following to your `Cargo.toml`:
```toml
gpui = { version = "*" }
```
* [Ownership and data flow](https://docs.rs/crate/gpui/src/_ownership_and_data_flow.rs)
Everything in GPUI starts with an `Application`. You can create one with `Application::new()`, and kick off your application by passing a callback to `Application::run()`. Inside this callback, you can create a new window with `App::open\_window()`, and register your first root view. See [gpui.rs](https://www.gpui.rs/) for a complete example.
### Dependencies
GPUI has various system dependencies that it needs in order to work.
#### macOS
On macOS, GPUI uses Metal for rendering. In order to use Metal, you need to do the following:
* Install [Xcode](https://apps.apple.com/us/app/xcode/id497799835?mt=12) from the macOS App Store, or from the [Apple Developer](https://developer.apple.com/download/all/) website. Note this requires a developer account.
>
> Ensure you launch Xcode after installing, and install the macOS components, which is the default option.
>
* Install [Xcode command line tools](https://developer.apple.com/xcode/resources/)
```bash
xcode-select --install
```
* Ensure that the Xcode command line tools are using your newly installed copy of Xcode:
```bash
sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer
```
## The Big Picture
GPUI offers three different [registers](https://en.wikipedia.org/wiki/Register_(sociolinguistics)) depending on your needs:
* State management and communication with `Entity`'s. Whenever you need to store application state that communicates between different parts of your application, you'll want to use GPUI's entities. Entities are owned by GPUI and are only accessible through an owned smart pointer similar to an `Rc`. See the `app::context` module for more information.
* High level, declarative UI with views. All UI in GPUI starts with a view. A view is simply an `Entity` that can be rendered, by implementing the `Render` trait. At the start of each frame, GPUI will call this render method on the root view of a given window. Views build a tree of `elements`, lay them out and style them with a tailwind-style API, and then give them to GPUI to turn into pixels. See the `div` element for an all purpose swiss-army knife of rendering.
* Low level, imperative UI with Elements. Elements are the building blocks of UI in GPUI, and they provide a nice wrapper around an imperative API that provides as much flexibility and control as you need. Elements have total control over how they and their child elements are rendered and can be used for making efficient views into large lists, implement custom layouting for a code editor, and anything else you can think of. See the `element` module for more information.
Each of these registers has one or more corresponding contexts that can be accessed from all GPUI services. This context is your main interface to GPUI, and is used extensively throughout the framework.
## Other Resources
In addition to the systems above, GPUI provides a range of smaller services that are useful for building complex applications:
* Actions are user-defined structs that are used for converting keystrokes into logical operations in your UI. Use this for implementing keyboard shortcuts, such as cmd-q. See the `action` module for more information.
* Platform services, such as `quit the app` or `open a URL` are available as methods on the `app::App`.
* An async executor that is integrated with the platform's event loop. See the `executor` module for more information.,
* The `[gpui::test]` macro provides a convenient way to write tests for your GPUI applications. Tests also have their own kind of context, a `TestAppContext` which provides ways of simulating common platform input. See `app::test\_context` and `test` modules for more details.
Currently, the best way to learn about these APIs is to read the Zed source code, ask us about it at a fireside hack, or drop a question in the [Zed Discord](https://zed.dev/community-links). We're working on improving the documentation, creating more examples, and will be publishing more guides to GPUI on our [blog](https://zed.dev/blog).

<a id="p20"></a>
### ↳ gpui 0.2.2 - Docs.rs
<https://docs.rs/crate/gpui/latest/features>

## gpui
There is very little structured metadata to build this page
from currently. You should check the
[main library docs](#p1),
[readme](#p19), or
[Cargo.toml](https://docs.rs/crate/gpui/latest/source/Cargo.toml.orig)
in case the author documented the features in them.
This version has **34** feature flags, **23** of them enabled by **default**.
### default
### font-kit (default)
### wayland (default)
### windows-manifest (default)
This feature flag does not enable additional features.
### x11 (default)
### blade-graphics (default)
### blade-macros (default)
### blade-util (default)
### bytemuck (default)
### calloop-wayland-source (default)
### cosmic-text (default)
### filedescriptor (default)
### open (default)
### wayland-backend (default)
### wayland-client (default)
### wayland-cursor (default)
### wayland-protocols (default)
### wayland-protocols-plasma (default)
### xkbcommon (default)
### as-raw-xcb-connection (default)
### ashpd (default)
### x11-clipboard (default)
### x11rb (default)
### xim (default)
### backtrace
### inspector
### leak-detection
### macos-blade
### objc2
### objc2-metal
### rand
### runtime\_shaders
This feature flag does not enable additional features.
### scap
### screen-capture
### test-support

<a id="p21"></a>
## ↳ gpui 0.2.2 - Docs.rs
<https://docs.rs/crate/gpui/latest/source/>

Zed's GPU-accelerated UI framework
* [ Crate
](#p19)
* [ Source
](#p21)
* [ Builds
](https://docs.rs/crate/gpui/latest/builds)
* [Feature flags
](#p20)
