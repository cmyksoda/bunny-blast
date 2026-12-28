// What happens in each clip. Everything before `shoot` gets there off camera.
const { UP, DOWN, LEFT, RIGHT, B } = require("./record.js");

const toDoor = [
  [5, 2.4],
  [10, 2.3],
  [14.2, 2.6],
  [16.6, 4.6],
  [18.6, 6.9],
  [19.4, 9.2],
  [19.4, 10.6],
];
const throughPool = [
  [19.4, 11.4],
  [19.4, 13.2],
  [18.6, 15.2],
  [15.6, 16.2],
  [12, 16],
  [9, 15.9],
];
const toBox = [
  [6.4, 16.6],
  [4.6, 18.2],
];
const upTheStep = [
  [2.6, 18.9],
  [1.6, 19.4],
  [2.8, 18.4],
];
const throughMint = [
  [5.6, 15.4],
  [5.5, 13.4],
  [5.8, 10.8],
  [5.8, 7.4],
  [4.6, 6.6],
];

// Everyone on the way gets some love off camera, so nobody stands in the picture. All but the last one: the
// game ends when they're all happy.
function befriend(p, ...way) {
  for (const stop of way) {
    p.go(stop);
    for (let calm = 0; calm < 2 && p.imps().length > 1; ) calm = p.love(6) ? 0 : calm + 1;
  }
}
const back = (way) => way.map(([x, y]) => [x, y]).reverse();

module.exports = {
  // Nobody touches anything, so there's only the song
  async music(p, name) {
    await p.listen(name, 2 * 512 + 60, 0);
    await p.listen("song", 7 * 384 + 60, 1);
  },
  // Once around the whole level: close along the posters, down the long hallway and around its bend, through
  // the pool, up the little step, and out through the mint room
  async walk(p, name) {
    befriend(p, ...toDoor, ...throughPool, ...toBox, ...throughMint);
    p.go(...back(throughMint), ...back(toBox), ...back(throughPool), ...back(toDoor), [2.2, 2.9]);
    p.face(0, 0, 3);
    p.run(30);
    p.shoot(name);
    p.go([4.6, 2.9], [7.6, 1.9], [10.4, 2.8], [13.4, 2.2], [16.2, 4.2], [18.4, 6.7], [19.4, 9.2]);
    p.go(...throughPool, ...toBox, ...upTheStep, ...throughMint, [4.5, 3.2], [7, 2.5]);
    p.run(20);
    await p.cut();
  },
};
