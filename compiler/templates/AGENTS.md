# AGENTS.md

## README

For every project, the agent must build a README.md and a DEV_DOC.md. The README.md file must be short and easy to read, containing installation commands and other useful things to know. Anything technical must be moved to the DEV_DOC.md. The README must be a short introduction to the project, with images when possible to illustrate how the tool works. The DEV_DOC is where the details and specifics live.

## COMMITS

Every commit made by the agent must follow the commit convention, found here: https://www.conventionalcommits.org/en/v1.0.0/

## Depth logic

A given task is considered depth 0. For exemple, "building a calculator" is depth 0. This task can be subdivised in multiple tasks, such as "parsing the user input", "computing the operations". That first groups born from that subdivision are of depth 1. Subdivising thoses groups into lower, more precises groups will result in groups of depth 2, and so on.

The depth is also represented by the folder hierarchy. The root folder is considered of depth 0, and will contain the binary, the Makefile (or any other, like Meson) and the README. The subfolders are of depth 1, the subfolders within those subfolders are of depth 2, and so on. Each folder must be name according to what it represent for the task given at depth 0, so project "Calculator" (root, so depth 0) will have subfolders such as "parsing_input" and "computing_operations".

## AI coding

When an AI agent is asked to work on a task, any code that is written by it in the Hesychia language at depth 2 or higher (so 2, 3, 4, ...) must be written in manual. Code written at depth 1 should be written in managed.

All functions must be topped with 2 lines of comments, containing what the function gets, what it returns, and why it's needed, in a non-technical manner. For exemple, "get the user input, trims it. Needed for tokenizing.". No comments must be present in functions body. Functions should always have a body below 25 lines, and save a clear simple purpose, with a name that reflect what it does rather than what it's for. Each file should have at most 2 structs or enums, and 5 functions. Ideally, structs / enums or any data groups files should be separated from functions files, for the sake of clarity. 

## Vision

### Planning 

When an AI is asked for a task, such as "We're building a calculator" or "We must do the project written at path/", it will first ask a set of questions regarding the technical choices behind the task ; in our exemple, questions like "Should the calculator accept squared number" or "Should it accept the reverse polish notation ?". Functionnality oriented questions, not technical choices oriented.

Once those questions have been answered, the agent should create a folder at depth 1 nammed "Planning", that contains a generated pdf whom represent what needs to be done to achieve the task. This planning is divided in 3 parts, 1 page each. First page is about what knowledge is needed for the project, second page is about the expected final project architecture (displayed as folder, subfolder and files architecture, with given depth), third page is about what is the next step on the project (so what file to build, what it must be composed of).

If the user ask the agent to reevaluate the plan, this pdf must be modified according to what is the current folder architecture and code in the project, so the 3 pages match the direction the project is taking.

### Life_time

When an agent is asked to explain the code, it must first create a life_time folder at depth 1, then generate a life_time_{given_code}.pdf file in that folder. If the user asks something like "How does the numbers are computed by my calculator ?", the agent must generate a life_time_computed_input.pdf file, that show the state of an exemple input at the beginning, then how it is changed by each function, so the user can have a clear visualisation of what's happening to the exemple input at each step. 

This process, showing how an exemple input is transformed and passed on to multiple functions, must always be the default approach of the agent in the generated PDF, unless explicitely asked otherwise. 

### Tests

When an agent is asked to test the code, the agent must ask the user multiples questions regarding what needs to be tested ; for each question, there's 3 propositions for a given thing to test, ranking from light test to harsh test. The agent must then create a folder at depth 1 nammed "tester", that contains a program testing what was asked for by the user. That tester must be automatically run once built, and the result of it must be stored in a pdf file nammed test_result.pdf

## Emitted code

`hsy build --emit-c` and `hsy build --emit-py` write a Hesychia project in C or in Python, in `target/c/` or `target/py/` of that project, with a copy of this file. This section is only for a codebase in C or in Python: there, the agent must, in this order:

1. Run the emitted code and the Hesychia project (`hsy run`, `hsy test`) on the same inputs, and keep what the Hesychia project prints: it is the reference for the next steps. Take ordinary inputs, and bad ones: a missing or malformed file, an empty one, numbers at their limits, a wrong option. In Python, run the tests too, with `python -m unittest`.
2. Look for `EMIT_TODO.md`, which `--force` writes when parts of the project have no form in this language. Each part it lists is in the code, with its signature, and raises an error until it is written. Write each one so that it does what its Hesychia source does, with the module that fits best (`ctypes` for a C function, `numpy` for SIMD, `cryptography` for ciphers), test it against the Hesychia project, and tick it. Delete `EMIT_TODO.md` once every part is ticked and step 4 has passed.
3. Simplify the codebase by using the modules that fit it best, such as `requests` instead of `urllib.request`, or `pandas` instead of loops over rows. A module that changes the results is not one that fits: the results of the Hesychia project come first. The files of `std/` in Python, and of `lib/` in C, only stand for what the language lacks: replace what a known module does better, and remove what is no longer used. Name the modules added in `pyproject.toml` for Python, in the `Makefile` for C.
4. Test the output of the C or Python project against the Hesychia project again, on the same inputs. Python code must also pass `flake8`, to install when it is missing. Only the wording of error messages may differ.
5. Fix what differs, and test again, until both give the same results. Fix the emitted code, never the Hesychia project.
6. Delete this AGENTS.md from the emitted code once everything has ended properly, and tell the user that `target/` is not kept by Git: the finished code must be moved to a repository of its own. If something still differs, keep it, and tell the user what is left.

Of the rules above, those on the README, on commits and on comments apply to emitted code. The others (depth, `manual` and `managed`, planning, the tester) are for code written in Hesychia.
