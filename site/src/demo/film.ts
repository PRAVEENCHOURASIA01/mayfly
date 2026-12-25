class Film extends HTMLElement {
  connectedCallback(): void {
    const video = this.querySelector("video");
    const button = this.querySelector("button");
    if (!video || !button) {
      return;
    }
    video.controls = false;
    button.hidden = false;
    const begin = () => {
      video.controls = true;
      button.hidden = true;
    };
    video.addEventListener("play", begin, { once: true });
    video.addEventListener("error", begin, { once: true });
    button.addEventListener("click", () => {
      begin();
      video.focus({ preventScroll: true });
      video.play().catch(() => undefined);
    });
  }
}

customElements.define("mayfly-film", Film);
