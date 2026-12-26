// Writes each phrase that VoiceOver says, with its time, to the file given:
// osascript -l JavaScript listen.js <file>
ObjC.import("Foundation");
function run([file]) {
  $.NSFileManager.defaultManager.createFileAtPathContentsAttributes(file, $(), $());
  const out = $.NSFileHandle.fileHandleForWritingAtPath(file);
  const write = (text) => out.writeData($(text + "\n").dataUsingEncoding($.NSUTF8StringEncoding));
  const reader = Application("VoiceOver");
  let last = "";
  for (;;) {
    try {
      const phrase = reader.running() ? reader.lastPhrase.content() : "";
      if (phrase && phrase !== last) {
        write(new Date().toISOString().slice(11, 23) + " " + phrase.replace(/\s+/g, " "));
      }
      last = phrase;
      delay(0.03);
    } catch (error) {
      delay(0.3);
    }
  }
}
