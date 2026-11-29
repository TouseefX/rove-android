import unittest

from linker_diagnostic import escape, extract


class LinkerDiagnosticTests(unittest.TestCase):
    def test_captures_linker_reason_even_after_long_command(self):
        log = ("compiling crate\nerror: linking with `cc` failed: exit status: 1\n"
               "  = note: " + "x" * 5000 + "\n"
               "          /usr/bin/ld: final link failed: No space left on device\n"
               "          collect2: error: ld returned 1 exit status\n"
               "error: could not compile `futures-macro`\n")
        result = extract(log)
        self.assertIn("linking with `cc` failed", result)
        self.assertIn("No space left on device", result)
        self.assertIn("long line truncated", result)
        self.assertNotIn("could not compile", result)
        self.assertLess(len(result), 5000)

    def test_non_linker_failure_does_not_produce_annotation(self):
        self.assertIsNone(extract("error[E0308]: mismatched types\n"))

    def test_ansi_and_annotation_escaping(self):
        text = "\x1b[31merror: linking with `cc` failed: 1\x1b[0m\n100% full\n"
        self.assertEqual(escape(extract(text)), "error: linking with `cc` failed: 1%0A100%25 full")


if __name__ == "__main__":
    unittest.main()
