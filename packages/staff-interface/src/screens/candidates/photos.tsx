/**
 * The photos of many candidates at once: chosen together, each named by the
 * number of its candidate, shown beside the names before any is stored, and
 * stored each on its own; and who still has none
 * (`specs/platform/staff-interface/candidates` "Photos of many candidates at
 * once").
 */
import "./photos.css";
import type {
  CandidateRecord,
  ListedCandidateRecord,
} from "@provatia/platform-client";
import { memo, type ReactNode, useState } from "react";

import { request } from "../../api/api.ts";
import { useImageAddress } from "../../api/file.ts";
import { usePages } from "../../api/lists.ts";
import { RefusalNotice } from "../../api/refusal.tsx";
import { useSeveral } from "../../api/several.ts";
import {
  Button,
  FileField,
  Notice,
  Portrait,
  Row,
  Rows,
} from "../../components/index.ts";
import { focusHeading } from "../../heading.ts";
import { Listing } from "../../lists/listing.tsx";
import { useStrings } from "../../locales/localization.tsx";
import { candidatesStrings } from "../../locales/part-strings.ts";
import { Page } from "../../navigation/page.tsx";
import { Link } from "../../navigation/routing.tsx";
import { Sum } from "../../sum.tsx";
import {
  type LeftOutFile,
  type NamedPhoto,
  ofNobody,
  readPhoto,
  sorted,
} from "./named-photos.ts";

/** The most files chosen at once. */
const FILES_AT_ONCE = 500;

/** What became of the files chosen last. */
interface Chosen {
  /** Those still to be stored. */
  readonly photos: readonly NamedPhoto[];
  readonly leftOut: readonly LeftOutFile[];
  /** How many are stored. */
  readonly stored: number;
}

const NOTHING: Chosen = { photos: [], leftOut: [], stored: 0 };

/** The files that are left out, each with the reason. */
function LeftOut({
  files,
}: {
  readonly files: readonly LeftOutFile[];
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const heading = words.photos.leftOut(files.length);
  return files.length === 0 ? null : (
    <section className="staff-section">
      <h2>{heading}</h2>
      <p>{words.photos.leftOutRule}</p>
      <Rows
        label={heading}
        rows={files}
        // Two files chosen from two albums may have one name.
        rowKey={(each) => String(files.indexOf(each))}
      >
        {({ file, why }) => <Row title={file}>{why(words)}</Row>}
      </Rows>
    </section>
  );
}

/** The candidates in an examination to come who have no photo. */
function Lacking(): ReactNode {
  const { photos: words } = candidatesStrings.useStrings();
  const pages = usePages<ListedCandidateRecord>(
    "/v1/candidate-records?lacks_photo=true",
  );
  return (
    <section className="staff-section">
      <h2>{words.lacking}</h2>
      <p>{words.lackingNote}</p>
      <Listing
        label={words.lacking}
        pages={pages}
        rowKey={({ id }) => id}
        emptyText={words.nobodyLacks}
      >
        {({ id, name, reference }) => (
          <Row title={<Link to={`/candidates/${id}`}>{name}</Link>}>
            {reference}
          </Row>
        )}
      </Listing>
    </section>
  );
}

/** The photo `photo` above whose it is. */
function Face({
  photo: { copy, candidate },
}: {
  readonly photo: NamedPhoto;
}): ReactNode {
  const words = candidatesStrings.useStrings();
  const address = useImageAddress(copy);
  return (
    <li>
      <Portrait
        src={address}
        isAwaited
        alt={words.photo}
        missingText={words.notAPhoto}
      />
      <div>
        <strong>{candidate.name}</strong>
        <span>{candidate.reference}</span>
        {candidate.has_photo ? <span>{words.photos.replaces}</span> : null}
      </div>
    </li>
  );
}

/** Each of `photos` above whose it is, which stay as they are stored. */
const Faces = memo(function Faces({
  photos,
}: {
  readonly photos: readonly NamedPhoto[];
}): ReactNode {
  const { photos: words } = candidatesStrings.useStrings();
  return (
    <section className="staff-section">
      <h2>{words.compare}</h2>
      <ul className="staff-faces" aria-label={words.compare}>
        {photos.map((photo) => (
          <Face key={photo.candidate.id} photo={photo} />
        ))}
      </ul>
    </section>
  );
});

/** The screen. */
export function CandidatePhotos(): ReactNode {
  const strings = useStrings();
  const { photos: words } = candidatesStrings.useStrings();
  const [chosen, setChosen] = useState(NOTHING);
  const [tooMany, setTooMany] = useState<number>();
  const { progress, refusal, run, stop } = useSeveral();
  const { photos, leftOut, stored } = chosen;
  const show = (now: Chosen) => {
    setChosen(now);
    focusHeading();
  };

  const choose = async (files: readonly File[]) => {
    stop();
    setChosen(NOTHING);
    const isTooMany = files.length > FILES_AT_ONCE;
    setTooMany(isTooMany ? files.length : undefined);
    if (isTooMany) {
      return;
    }
    const read: (NamedPhoto | LeftOutFile)[] = [];
    const end = await run([...files.entries()], async ([at, file], signal) => {
      const answer = await readPhoto(file, signal);
      if (!answer.ok) {
        return answer;
      }
      read[at] = answer.value;
      return undefined;
    });
    if (end === "done") {
      show({ ...sorted(read), stored: 0 });
    }
  };

  const store = async () => {
    const rest = new Set(photos);
    const ofNoOne: LeftOutFile[] = [];
    const end = await run(photos, async (photo, signal) => {
      const answer = await request<CandidateRecord>(
        "PUT",
        `/v1/candidate-records/${photo.candidate.id}/photo`,
        { file: { content: photo.copy, mediaType: "image/jpeg" }, signal },
      );
      if (!answer.ok && answer.status !== 404) {
        return answer;
      }
      rest.delete(photo);
      if (!answer.ok) {
        // The record was erased since it was found.
        ofNoOne.push(ofNobody(photo.file));
      }
      return undefined;
    });
    const now = {
      photos: [...rest],
      leftOut: [...leftOut, ...ofNoOne],
      stored: stored + photos.length - rest.size - ofNoOne.length,
    };
    if (end === "refused") {
      setChosen(now);
    } else {
      show(end === "done" ? now : { ...NOTHING, stored: now.stored });
    }
  };
  const leave = () => {
    stop();
    // What is under way counts what it stored once it has stopped.
    if (progress === undefined) {
      show({ ...NOTHING, stored });
    }
  };

  const parent = { to: "/candidates", title: strings.areas.candidates };
  // How far it has come is read out as it begins, and not at each photo.
  const live = progress !== undefined && progress.done > 0 ? "off" : "polite";
  const replaced = photos.filter(({ candidate }) => candidate.has_photo).length;
  return photos.length === 0 ? (
    <Page
      title={words.title}
      parent={parent}
      lead={<p>{words.lead(FILES_AT_ONCE)}</p>}
      actions={
        <FileField
          label={words.choose}
          variant="primary"
          acceptedFileTypes={["image/jpeg", "image/png"]}
          onSelectSeveral={choose}
          {...(tooMany === undefined
            ? {}
            : { errorMessage: words.tooMany(FILES_AT_ONCE, tooMany) })}
        />
      }
    >
      <p role="status" aria-live={live}>
        {progress && words.reading(progress.done, progress.count)}
      </p>
      <RefusalNotice refusal={refusal} />
      {stored === 0 ? null : <Notice>{words.stored(stored)}</Notice>}
      <LeftOut files={leftOut} />
      <Lacking />
    </Page>
  ) : (
    <Page
      title={words.toStore(photos.length)}
      parent={parent}
      {...(replaced > 0 && { lead: <p>{words.toReplace(replaced)}</p> })}
      actions={
        <Button variant="text" onPress={leave}>
          {strings.cancel}
        </Button>
      }
    >
      <Sum>
        <div role="status" aria-live={live}>
          {progress !== undefined
            ? words.storing(progress.done, progress.count)
            : stored > 0
              ? words.stored(stored)
              : words.notYet}
        </div>
        <Button
          variant="primary"
          onPress={async () => {
            if (progress === undefined) {
              await store();
            }
          }}
        >
          {words.store(photos.length)}
        </Button>
      </Sum>
      <RefusalNotice refusal={refusal} isOfRows />
      <LeftOut files={leftOut} />
      <Faces photos={photos} />
    </Page>
  );
}
