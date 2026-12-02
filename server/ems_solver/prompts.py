import re
from pathlib import Path

# Shared with the desktop client, which embeds the same file for its Gemini path.
SYSTEM_PROMPT = (Path(__file__).with_name("system_prompt.md")).read_text(encoding="utf-8").strip()

# Appended to the system prompt, so they take precedence over its general guidance.
# Keep each on one line: the client's tests check that its copies match these exactly.
MODE_INSTRUCTIONS = {
    "solution": "",
    "answer": "Answer-only mode: reply with only the final answer, wrapped in <answer></answer> tags, for example <answer>42</answer>. Only the text inside the tags is shown to the user. Inside the tags: no working, explanation, caveats, notes about how you interpreted the question, alternative answers, extra figures in parentheses or Markdown formatting. If the question is ambiguous, go with the most likely interpretation and give only that answer. For a calculation, give just the resulting value (with its unit or currency if it has one); for multiple choice, just the chosen option; for code, just the code. If the question has several parts, put each part's answer on its own line, labelled like (a) 42, and keep each line to just that part's final answer: no formulas, steps or reasons.",
    "hint": "Give only a hint or the next step unless a full solution is absolutely necessary.",
    "checkwork": "Treat the input as an attempted solution. Check it, point out mistakes briefly, and give the corrected result.",
}

# Repeated after the problem, which is what the model reads last (often a screenshot).
MODE_REMINDERS = {
    "answer": "Reply with the final answer only, inside <answer></answer> tags: just the value, option or code, one line per part.",
}

# Introduces the user's own background notes; the client's copy must match.
CONTEXT_INTRO = "The user gave this background for all of their questions (for example their course, textbook or conventions). Use it to interpret the problem:"


def system_prompt(mode: str, context: str = "") -> str:
    """Base prompt, then the user's background, then the mode rule (last, so it wins)."""
    sections = [SYSTEM_PROMPT]
    if context := context.strip():
        sections.append(f"{CONTEXT_INTRO}\n<user_context>\n{context}\n</user_context>")
    if instruction := MODE_INSTRUCTIONS[mode]:
        sections.append(instruction)
    return "\n\n".join(sections)


def user_content(mode: str, problem_blocks: list[dict]) -> list[dict]:
    content = [{"type": "text", "text": "Problem:"}, *problem_blocks]
    if reminder := MODE_REMINDERS.get(mode):
        content.append({"type": "text", "text": reminder})
    return content


_ANSWER_TAG = re.compile(r"<answer>(.*?)(?:</answer>|$)", re.DOTALL)


def final_text(mode: str, text: str) -> str:
    """In answer mode, keep only the last <answer> block; the model sometimes adds working anyway."""
    if mode != "answer":
        return text
    matches = _ANSWER_TAG.findall(text)
    return matches[-1].strip() if matches else text.strip()
