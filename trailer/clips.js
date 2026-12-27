// What happens in each clip. Everything before `shoot` gets there off camera.
const { UP, DOWN, LEFT, RIGHT, B } = require("./record.js");

const alongHall = [
  [5, 2.4],
  [10, 2.3],
];
const roundBend = [
  [14.2, 2.6],
  [16.6, 4.6],
  [18.6, 6.9],
  [19.4, 9.2],
];
const throughPool = [
  [19.4, 11.4],
  [19.4, 13.2],
  [18.6, 15.2],
  [15.6, 16.2],
];
const toLedge = [
  [12, 16],
  [9, 15.9],
  [6.8, 16.8],
  [5.2, 18.3],
  [2.4, 18.5],
];

// Everyone on the way gets some love off camera, so nobody stands in the picture.
function befriend(p, ...way) {
  for (const stop of way) {
    p.go(stop);
    p.clear(6);
  }
}
const back = (way) => way.map(([x, y]) => [x, y]).reverse();

module.exports = {
  // Nobody touches anything, so there's only the song
  async music(p, name) {
    await p.listen(name, 2 * 512 + 60, 0);
    await p.listen("song", 7 * 384 + 60, 1);
  },
  // Close along the posters and around the bend
  async tiles(p, name) {
    befriend(p, ...alongHall, ...roundBend);
    p.go(...back(roundBend), [6, 2.2], [3.4, 2.9]);
    p.face(0, 0, 3);
    p.run(30);
    p.shoot(name);
    p.go([6, 2.9], [9.4, 1.9], [12.4, 2.7], [15, 2.5], [17.2, 5.4], [18.9, 7], [19.6, 9.4]);
    p.face(140);
    p.run(200);
    await p.cut();
  },
  // The long hallway, straight on, and what comes out of the haze behind the bend
  async fog(p, name) {
    befriend(p, ...alongHall, ...roundBend);
    p.go(...back(roundBend), ...back(alongHall), [1.8, 2.5]);
    p.face(0, 0, 3);
    p.run(30);
    p.shoot(name);
    p.go(...alongHall, ...roundBend);
    p.run(260);
    await p.cut();
  },
  // The pool, the passage, and up on the ledge
  async all(p, name) {
    befriend(p, ...alongHall, ...roundBend, ...throughPool, ...toLedge);
    p.go(...back(toLedge), ...back(throughPool), [19.4, 10.6]);
    p.face(64, 0, 3);
    p.run(120);
    p.shoot(name);
    p.go(...throughPool, ...toLedge);
    p.face(0);
    p.run(360);
    await p.cut();
  },
};
