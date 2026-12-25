import { expect, test } from "vitest";

import { ENGLISH as EXAMINATIONS } from "../../../../src/locales/examinations/english.ts";
import { RoomStaff } from "../../../../src/screens/examinations/room-staff.tsx";
import {
  answerRequests,
  drawn,
  refuseRequests,
  showScreen,
} from "../../../support.tsx";

const WORDS = EXAMINATIONS.examinations;

/** An active staff member of the role `role`, assigned to `room`. */
function member(name: string, role: string, room: string | null) {
  return {
    id: `stf_${name}`,
    display_name: name,
    active: true,
    roles: [role],
    assignments: [{ examination: "exm_1", room }],
  };
}

/** platform/staff-interface/examinations#Room without an invigilator */
test("the page of an examination names who watches over each room, and the room nobody does", async () => {
  answerRequests(() => ({
    data: [
      member("Ani", "invigilator", "Lab 2"),
      member("Budi", "coordinator", null),
      member("Citra", "marker", "Lab 3"),
      { ...member("Dewi", "invigilator", "Lab 3"), active: false },
      {
        ...member("Eka", "invigilator", "Lab 3"),
        assignments: [{ examination: "exm_2", room: "Lab 3" }],
      },
    ],
  }));
  const { host, show } = showScreen(
    <RoomStaff
      examination={{ id: "exm_1", rooms: ["Lab 2", "Lab 3"] } as never}
    />,
  );
  const rooms = () =>
    [...host.querySelectorAll("li")].map((row) => row.textContent);
  await expect.poll(rooms).toEqual(["Lab 2Ani and Budi", "Lab 3Budi"]);

  answerRequests(() => ({ data: [member("Ani", "invigilator", "Lab 2")] }));
  show(null);
  show(
    <RoomStaff
      examination={{ id: "exm_1", rooms: ["Lab 2", "Lab 3"] } as never}
    />,
  );
  await expect
    .poll(rooms)
    .toEqual([
      "Lab 2Ani",
      `Lab 3${WORDS.roomWithoutStaff} ${WORDS.assignStaff}`,
    ]);
});

/** platform/staff-interface/loading#List of examinations that is not read */
test("a room is not said to be without staff while the staff are not read", async () => {
  const asked = refuseRequests(() => true);
  const { host } = showScreen(
    <RoomStaff examination={{ id: "exm_1", rooms: ["Lab 2"] } as never} />,
  );
  await expect.poll(asked).toHaveLength(1);
  await drawn();
  expect(host.textContent).toBe("");
});
