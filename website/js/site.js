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
          mountFocus(stage, frame);
        }
      })
      .catch(function () {
        frame.hidden = true;
        stage.classList.add("is-missing");
        note.hidden = false;
      });
  }

  function mountFocus(stage, frame) {
    var hint = document.createElement("div");
    hint.className = "stage-focus-hint";
    hint.textContent =
      document.documentElement.lang === "es" ? "Haz clic para jugar" : "Click to play";
    stage.appendChild(hint);

    function sync() {
      stage.classList.toggle("is-focused", document.activeElement === frame);
    }
    window.addEventListener("blur", sync);
    window.addEventListener("focus", sync);
    document.addEventListener("focusin", sync);
    document.addEventListener("focusout", sync);
    frame.addEventListener("focus", sync);
    frame.addEventListener("blur", sync);
    setInterval(sync, 400);

    frame.addEventListener("load", function () {
      try {
        if (frame.contentWindow) frame.contentWindow.focus();
      } catch (e) {
        /* another origin, or a browser that refuses the focus */
      }
      try {
        var inner = frame.contentWindow;
        if (!inner) return;
        var mark = function () {
          stage.classList.add("is-focused");
        };
        inner.addEventListener("pointerdown", mark);
        inner.addEventListener("focus", mark);
      } catch (e) {
        /* the frame's document is not ours to listen on */
      }
      sync();
    });
  }
})();
