#### AI foundations

# Context

Now that you understand how AI models work, here is how to improve the quality of their output.

You might think to improve the model output you need to write better prompts. And that will certainly help, but it's missing the bigger point: **working with AI models is all about managing the context you provide them**.

You can think about this like cooking. Say you're making a soup.

You have many inputs into the cooking process with all of the ingredients. You follow some path or recipe, keeping track of your progress along the way. And at the end, you have a tasty soup as a result.

Different chefs might add or modify the ingredients to their taste, and even if you follow the same recipe exactly, it might taste slightly different at the end.

Working with AI models is similar. Here is the same idea for coding:

1. You can have many inputs, like your current codebase and files, and a prompt to tell the AI model what you want to achieve
2. You follow a plan, sometimes human generated or suggested by the model itself, which can then create a todo list and check items off as it completes tasks
3. At the end, you get generated code you can apply to your project

## System and user prompts

Your inputs, as well as the model outputs, all become part of the "context". Think of the context like a long list, where the AI model keeps a working memory for the conversation.

At the start of the list is a system prompt. This is how the tool creator can inject some instructions or style for the model to follow. It's trying to help nudge the output in a certain direction, including defining specific rules to follow.

Then you have the user message or prompt. This could be any directions you want to give the model. For example, adding a new route to manage user accounts. You don't have to use proper spelling or grammar, as AI models are surprisingly good at figuring out what you meant, but it still can't hurt.

This doesn't have to be only text. Many AI products now support attaching images, where the underlying AI model can read and understand the contents of the image and include that text representation in the context.

**Check your understanding: Which items are part of the model’s context during a chat?**

## Including context

Tools like Grok Build can automatically include other relevant information in the input context based on the state of your codebase. For example, your open files, the output from your terminal, linter errors, and more.

After you send inputs to the model, it generates and returns output. For simple questions, this might be text. For coding use cases, this could be snippets of code to apply to your codebase. Everything returned from the model is part of the output context.

Your conversation may go on for many "turns" back and forth between you and the AI model. Every message in the conversation, including both inputs and outputs, is stored as part of the working memory in context.

The length of this list grows over time. This is important to note. As in a conversation with a human, there's only so much context you can keep in your brain at one time.

As the conversation goes on for a while, it gets harder to remember things people might have said 3 hours ago. This is why understanding and managing context will be an important skill to learn.

## Context limits

Every AI model also has a different context limit, where it will no longer accept further messages in the conversation, so many AI tools give the user feedback on how close they are to those limits or provide ways to compress and summarize the current conversation to stay under the limit.

\[Figure: How adding more turns grows the context window of a conversation]

The first turn holds the user message and the model response. Each later turn takes the previous turn as its input and adds a new model response, so the conversation grows toward the context window's limit, 200K tokens here.

Later chapters show how to manage context in Grok Build. So far, this chapter has covered context you control, like text or images. What if the model could retrieve context itself?

That's where tool calling comes in.
