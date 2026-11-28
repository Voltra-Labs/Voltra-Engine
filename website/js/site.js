// Show a note when a sample's web build is not beside the page.
// The Pages workflow copies those builds in; a checkout of the repo does not.
(function () {
  var stages = document.querySelectorAll("[data-demo]");
  for (var i = 0; i < stages.length; i++) {
    probe(stages[i]);
  }

  function probe(stage) {
    var base = stage.getAttribute("data-demo");
    var frame = stage.querySelector("iframe");
    var note = stage.querySelector(".demo-missing");
    if (!base || !frame || !note) {
      return;
    }
    // Point the frame at the build only once game.js is there, so a checkout
    // without the wasm export does not show the server's 404 inside the frame.
    var src = frame.getAttribute("data-src");
    frame.removeAttribute("src");
    fetch(base + "game.js", { method: "GET", cache: "force-cache" })
      .then(function (response) {
        if (!response.ok) {
          throw new Error("missing");
        }
        if (src) {
          frame.src = src;
        }
      })
      .catch(function () {
        frame.hidden = true;
        stage.classList.add("is-missing");
        note.hidden = false;
      });
  }
})();
