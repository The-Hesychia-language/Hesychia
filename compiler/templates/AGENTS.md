# AGENTS.md

## README

For every project, the agent must built a README.md and a DEV_DOC.md. The README.md file must be short and easy to read, containing installations commands and other useful things to know. Anything technical must be move to the DEV_DOC.md. The README must be a short introduction to the project, with images when possible to illustrate how the tool works. The DEV_DOC is where the details and specificity leaves. 

## COMMITS

Every commits done by the agent must follow the commit convention, found here : https://www.conventionalcommits.org/fr/v1.0.0-beta.3/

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
