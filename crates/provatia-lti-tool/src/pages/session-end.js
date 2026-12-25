// Shows #session-ended in the player's place once the kernel refuses the
// candidate session token of the launch, which only another launch replaces.
// The player's store in this browser keeps the answers it has not sent.
addEventListener("provatia-player-failed", ({ error, target }) => {
  if (error.name === "ProblemError" && error.status === 401) {
    const ended = document.getElementById("session-ended");
    document.title = ended.dataset.title;
    target.replaceWith(ended.content);
  }
});
