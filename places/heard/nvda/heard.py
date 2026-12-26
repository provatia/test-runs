"""A synthesizer for NVDA that writes down what a person would hear, and
takes the time that a fast voice takes to say it, so that a phrase another one
cuts off is written as cut off. NVDA loads it from its scratchpad directory;
the environment variable HEARD names the file."""

import os
import queue
import threading
import time
from collections import OrderedDict

import synthDriverHandler
from speech.commands import CharacterModeCommand, IndexCommand, LangChangeCommand
from synthDriverHandler import synthDoneSpeaking, synthIndexReached

LETTERS_A_SECOND = 30


class SynthDriver(synthDriverHandler.SynthDriver):
    name = "heard"
    description = "Writes down what is heard"
    supportedSettings = ()
    supportedCommands = {IndexCommand, LangChangeCommand, CharacterModeCommand}
    supportedNotifications = {synthIndexReached, synthDoneSpeaking}

    @classmethod
    def check(cls):
        return True

    def __init__(self):
        super().__init__()
        self._file = open(os.environ["HEARD"], "a", encoding="utf-8", buffering=1)
        self._sequences = queue.Queue()
        self._turn = 0
        self._language = ""
        threading.Thread(target=self._speak_all, daemon=True).start()

    def _get_voice(self):
        return self.name

    def _getAvailableVoices(self):
        return OrderedDict({self.name: synthDriverHandler.VoiceInfo(self.name, self.description)})

    def _get_rate(self):
        """NVDA divides by it where it speaks a formula."""
        return 50

    def terminate(self):
        self._turn += 1
        self._sequences.put(None)

    def speak(self, sequence):
        self._sequences.put((self._turn, list(sequence)))

    def cancel(self):
        self._turn += 1

    def pause(self, switch):
        pass

    def _write(self, text):
        now = time.time()
        clock = time.strftime("%H:%M:%S", time.gmtime(now)) + ".%03d" % (now % 1 * 1000)
        self._file.write(clock + " " + " ".join(text.split()) + "\n")

    def _say(self, turn, texts):
        text = " | ".join(texts)
        if not text:
            return
        self._write((f"[{self._language}] " if self._language else "") + text)
        until = time.monotonic() + len(text) / LETTERS_A_SECOND
        while time.monotonic() < until:
            if turn != self._turn:
                said = len(text) - round((until - time.monotonic()) * LETTERS_A_SECOND)
                self._write(f"… cut off after “{text[:said][-60:]}”")
                return
            time.sleep(0.01)

    def _speak_all(self):
        while True:
            taken = self._sequences.get()
            if taken is None:
                return
            turn, sequence = taken
            texts = []
            for item in sequence:
                if turn != self._turn:
                    break
                if isinstance(item, str):
                    if item.strip():
                        texts.append(item.strip())
                elif isinstance(item, LangChangeCommand):
                    self._say(turn, texts)
                    texts = []
                    self._language = item.lang or ""
                elif isinstance(item, IndexCommand):
                    self._say(turn, texts)
                    texts = []
                    if turn == self._turn:
                        synthIndexReached.notify(synth=self, index=item.index)
            if turn == self._turn:
                self._say(turn, texts)
            if turn == self._turn and self._sequences.empty():
                synthDoneSpeaking.notify(synth=self)
