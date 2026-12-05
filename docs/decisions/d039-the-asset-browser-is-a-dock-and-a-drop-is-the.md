# The asset browser is a dock, and a drop is the placement

Unity's Project window, Unreal's Content Browser and Godot's FileSystem dock are
the same panel three times: a listing of the asset root, a thumbnail per entry,
and a drag that ends either on the scene or on a property field. All three dock
it rather than opening it as a picker, and all three instantiate where the
pointer released. Adopted whole — a modal picker cannot be dragged from, and a
sprite that appears at the origin has to be moved for no reason.

Two pieces of theirs are not adopted. There is no folder-tree pane beside the
tiles: it is a second tree next to the hierarchy, and Unreal's path bar reaches
the same directories in one row. And a directory is not scanned recursively into
one flat "all assets" view; the tree on disk is the tree on screen.

The listing lives in `fanalor-assets` (`browse::list`) and the panel in the
editor, on the seam this crate already has — `AssetWatcher` produces paths and
`Textures` consumes them, with `fanalor_core::App` joining the two. `browse`
knows about names, directories and extensions, and nothing about the GPU.

Everything under the root is listed, including files no loader claims. Those are
dimmed and cannot be dragged: hiding them reads as a failed copy, and letting
them be dragged would promise a loader that does not exist. Dotfiles are the one
exception, because `.gitkeep` and `.DS_Store` are bookkeeping.

The listing is re-read on a 1-second throttle rather than per frame or on a
button. Per frame is a syscall storm for a picture that changes a few times an
hour; a button is stale exactly when it matters, which is the moment an artist
alt-tabs back from an image editor. The asset watcher — which is already
running — is not the answer: it filters to the extensions that can become
textures, and this panel also lists directories and everything else.

A texture dropped on the viewport spawns a sprite named after the file, sized to
the texture's aspect with its longest side at the default scale, in one undo
entry, and refused outside `Editing` like every other edit. A texture dropped on
the inspector's texture field assigns it, and beats whatever was half-typed in
the box, because a drop is the more deliberate of the two gestures.
