// A local illustration. A step changes one decision. Back restores the prior view.
(() => {
  "use strict";
  const byId = id => document.getElementById(id);
  const steps = [
    ["Identity", "Which Jo?", "Two students go by Jo. Mira checks with the one who offered to help. Add his workshop identity so she can recognize him again.", "Add Jo’s identity", "join"],
    ["Collection", "One place for two notes", "Mira opens Notes. She writes directions for Friday and a packing list for Saturday. Save both in her notes collection at the workshop.", "Save both notes", "save"],
    ["Permission", "Share just one note", "Mira uses Publisher to announce the repair. Jo opens the feed in Reader. He can see the link. Give him permission to read the directions too.", "Share Friday’s note", "permission"],
    ["Group", "Who can join the chat?", "The workshop keeps a list of people in the irrigation class. Form a group with Mira and Jo and let members talk in the class chat.", "Form the class group", "form"],
    ["Withdrawal", "Stop sharing the note", "Suppose Mira cancels the visit but Jo stays in class. What will Jo still be able to open if she withdraws his permission?", "Withdraw permission", "permission"],
    ["Sharing", "The visit is back on", "Mira has corrected the directions to say “Meet at the north gate.” Let Jo read them again with the same link.", "Share the note again", "reshare"],
    ["Provider", "Move the collection", "The cooperative offers cheaper storage. Move both notes there. Will Jo’s permission at the workshop work with the new provider?", "Move Notes to the co-op", "move"],
    ["Agreement", "Meet the growers", "The growers’ association runs its own network. The workshop agrees to consider its members for visits. The growers want to introduce Sam.", "Connect the networks", "visit"],
    ["Visit", "May Sam visit?", "Lee runs the workshop network. Lee can let Sam read class handouts for one week on the strength of the growers’ recommendation.", "Approve a week for Sam", "visit"]
  ];

  const initial = () => ({
    jo: false, notes: false, member: false, shared: false,
    moved: false, linked: false, visiting: false, corrected: false
  });
  let state = initial();
  let history = [];
  let sandbox;
  const free = () => Boolean(sandbox);

  function change(action) {
    switch (action) {
      case "join":
        state.jo = true;
        return "The workshop recognizes Jo. He hasn’t joined the class yet.";
      case "save":
        state.notes = true;
        return "The workshop’s Identity Data Service (IDS) keeps both signed notes. Jo can’t open either one yet.";
      case "reshare":
      case "permission":
        if (action === "reshare") state.corrected = true;
        state.shared = !state.shared;
        if (!state.shared) {
          return "Jo can’t fetch the note again. He keeps any copy he saved." +
            (state.member ? " His class chat still works." : "");
        }
        return "The storage service lets Jo read Friday’s note. “Meet at the " +
          (state.corrected ? "north gate" : "orchard") + ".” The packing list stays private.";
      case "form":
        state.member = true;
        return "Jo can open the chat through the group and the note through Mira. Two decisions.";
      case "membership":
        state.member = !state.member;
        return (state.member ? "Jo can join the chat." : "Jo leaves the class and loses access to the chat.") +
          (state.shared ? " He can still read Friday’s note." : " Friday’s note stays closed.");
      case "move": {
        const hadAccess = state.shared;
        state.moved = !state.moved;
        state.shared = false;
        return "The directory (IRS) now points to the " + (state.moved ? "cooperative" : "workshop") +
          ". Jo keeps his link. " +
          (hadAccess ? "The old permission stayed behind." : "It still needs permission.") +
          " Mira can share it at the new provider.";
      }
      case "visit":
        if (!state.linked) {
          state.linked = true;
          return "The growers vouch for Sam. She still needs the workshop’s approval.";
        }
        state.visiting = !state.visiting;
        return state.visiting
          ? "Sam can read the handouts. She gets no access to Mira’s notes. Nothing changes for Jo."
          : "Sam’s visit ends. She loses the handouts and remains a member of the growers’ association.";
    }
  }

  function access(id, exists, allowed) {
    const field = byId(id);
    field.textContent = !exists ? "—" : allowed ? "Yes" : "No";
    field.classList.toggle("allowed", allowed);
  }

  function draw(message) {
    const s = state;
    for (const element of document.querySelectorAll("[data-show]")) {
      element.classList.toggle("absent", !s[element.dataset.show]);
    }
    byId("joLabel").classList.toggle("pending", !s.jo);
    byId("guestLabel").textContent = s.visiting ? "Sam visits" : "Sam applies";
    access("friday", s.notes, s.shared);
    access("saturday", s.notes, false);
    access("chat", s.member || free(), s.member);
    byId("keeper").textContent = s.notes
      ? "Mira’s notes are stored by the " + (s.moved ? "cooperative." : "workshop.")
      : "Mira hasn’t saved her notes yet.";

    const index = history.length;
    const [concept, title, description, button] = steps[index] || [];
    byId("count").textContent = free() ? "Your turn" : (index + 1) + " / " + steps.length + "   ·   " + concept;
    byId("marks").hidden = free();
    Array.from(byId("marks").children).forEach((mark, i) => mark.classList.toggle("reached", i <= index));
    byId("question").textContent = free() ? "Change one decision" : title;
    byId("context").textContent = free()
      ? "Give Jo the note and take him out of class. Then move the collection. What changed?"
      : description;
    byId("tour").hidden = free();
    byId("choices").hidden = !free();
    byId("act").textContent = button || "";
    byId("back").disabled = !index;
    const labels = {
      permission: s.shared ? "Withdraw permission" : "Share Friday’s note",
      membership: s.member ? "Remove Jo from class" : "Add Jo to class",
      move: s.moved ? "Move back to workshop" : "Move Notes to co-op",
      visit: !s.linked ? "Connect the networks" : s.visiting ? "End Sam’s visit" : "Approve Sam’s visit"
    };
    for (const control of byId("choices").querySelectorAll("[data-action]")) {
      control.textContent = labels[control.dataset.action];
    }
    byId("change").textContent = message;
  }

  function explore(completed) {
    sandbox = {state, history};
    // Free play starts with a populated example. Keep the guided exercise intact.
    if (!completed) {
      state = {...initial(), jo: true, notes: true, shared: true, member: true, corrected: true};
    }
    draw(completed || "In this example Jo is in class and Mira has shared Friday’s note with him.");
    byId("choices").querySelector("button").focus({preventScroll: true});
  }

  byId("act").onclick = () => {
    const action = steps[history.length][4];
    history.push({state: {...state}, message: byId("change").textContent});
    const result = change(action);
    if (history.length === steps.length) explore(result);
    else draw(result);
  };
  function undo() {
    const previous = history.pop();
    state = previous.state;
    draw(previous.message);
    if (!history.length) byId("act").focus({preventScroll: true});
  }
  byId("back").onclick = undo;
  byId("explore").onclick = () => explore();
  byId("resume").onclick = () => {
    state = sandbox.state;
    history = sandbox.history;
    sandbox = null;
    if (history.length === steps.length) undo();
    else draw("You’re back at " + steps[history.length][0].toLowerCase() + " in the story.");
    byId("act").focus({preventScroll: true});
  };
  byId("choices").addEventListener("click", event => {
    const action = event.target.dataset.action;
    if (action) draw(change(action));
  });
  byId("reset").onclick = () => {
    byId("computers").querySelector("input[checked]").checked = true;
    sandbox = null;
    history = [];
    state = initial();
    draw("You’re starting again with Mira at the workshop.");
    byId("act").focus({preventScroll: true});
  };

  for (const step of steps) byId("marks").append(document.createElement("i"));
  draw("Each choice changes the map. Watch what Jo can open below it.");
  byId("still").hidden = true;
  for (const id of ["lab", "caption", "reset"]) byId(id).hidden = false;
})();
