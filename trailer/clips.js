// What happens in each clip. Everything before `shoot` gets there off camera.
const { UP, DOWN, LEFT, RIGHT, B } = require("./record.js");

const toHall = [
  [4.4, 6.4],
  [4.5, 7.6],
];
const toTea = [
  [4.5, 9],
  [4.5, 11.2],
  [3.4, 12.3],
  [2.1, 12.6],
  [1.5, 13.5],
  [1.6, 15.4],
]; // the green striped room
const toBig = [
  [4.6, 4.9],
  [5.6, 4.9],
  [7.5, 5],
  [9.2, 5],
]; // the tall striped room, through the door

// Through the green room to the big pink one, and everyone there gets some love
function bigRoom(p) {
  p.go(...toHall, ...toTea, [2.6, 16.4]);
  p.clear(6);
  p.go([4.5, 16.4], [4.6, 18], [7.2, 18]);
  p.face(0);
  p.clear(8);
  p.go([10.4, 18]);
  p.face(0);
  p.clear(8);
  p.go([13, 18.2]);
  p.face(0);
  p.clear(12);
}

module.exports = {
  // Nobody touches anything, so there's only the song
  async music(p, name) {
    await p.listen(name, 2 * 512 + 60, 0);
    await p.listen("song", 7 * 384 + 60, 1);
  },
  // Down the slanted hallway and into the green room
  async engine(p, name) {
    p.go(...toHall);
    p.face(64);
    p.run(20);
    p.shoot(name);
    p.go(...toTea, [2.6, 16.4]);
    p.clear(4);
    p.run(120);
    await p.cut();
  },
  // Forward, both sideways, back, and all the way around
  async movement(p, name) {
    bigRoom(p);
    p.go([12.6, 17.6, 0.15]);
    p.face(10, 0, 3);
    p.run(30);
    p.shoot(name);
    p.run(50, UP);
    p.run(40, B | RIGHT);
    p.run(56, B | LEFT);
    p.run(30, B | RIGHT);
    p.run(44, DOWN);
    p.run(128, RIGHT);
    p.run(70, UP);
    await p.cut();
  },
  // Out of the pit, under a low doorway, and up into the far room
  async heights(p, name) {
    p.go(...toBig);
    p.clear(9);
    p.go([11, 6]);
    p.clear(9);
    p.go([12, 5], [12, 2.2]);
    p.face(64);
    p.run(30);
    p.shoot(name);
    p.go([12.2, 4.6], [14, 5], [16.4, 4.9], [18, 3.6]);
    p.clear(3);
    p.run(160);
    await p.cut();
  },
  // The big room comes out of the haze
  async fog(p, name) {
    bigRoom(p);
    p.go([10, 18], [6.4, 18, 0.2]);
    p.face(0, 0, 3);
    p.run(30);
    p.shoot(name);
    p.run(40);
    p.go([10.5, 18], [14, 18], [18.6, 18.4]);
    p.face(118);
    p.run(140);
    await p.cut();
  },
  // A straight walk
  async bob(p, name) {
    p.go(...toBig);
    p.clear(9);
    p.go([11.8, 7]);
    p.clear(9);
    p.go([12, 7.8, 0.2]);
    p.face(64, 0, 3);
    p.run(20);
    p.shoot(name);
    p.go([12, 12.4], [12.9, 13.4], [18.8, 13.5], [19.5, 12.6], [19.5, 9], [18.6, 7]);
    p.run(120);
    await p.cut();
  },
  // The door opens, and two grumpy imps are behind it
  async love(p, name) {
    p.go([4.4, 5]);
    p.face(0);
    p.run(20);
    p.shoot(name);
    p.go([5.6, 4.9], [7.6, 5], [8.8, 5]);
    p.clear(9);
    p.run(120);
    await p.cut();
  },
};
