// GD9 standalone debugger sample. Editor-only: does not run in the game.
// Open Script Editor, set a source breakpoint at line 5 and Launch breakpoint.
function gd9PreviewScore(): number {
    const seed: number = 7;
    const result: number = seed + 3;
    return result;
}
gd9PreviewScore();
