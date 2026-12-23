#### AI foundations

# How AI models work

This chapter explains how AI models work.

You can think of them like super intelligent, general purpose API endpoints. In the same way you would integrate the Stripe API to handle payments, or Twilio to send text messages, you can call an AI model to solve a variety of tasks.

The biggest difference is: **you are not guaranteed to get the same results every time**.

## Deterministic vs. probabilistic

Traditional software is deterministic. Given some input, if you run the program again, you will get the same output. A developer has explicitly written code to handle the paved path.

AI models are not this way. They are probabilistic. This means there are many different paths the model might take given the same input.

\[Figure: Two different paths to take, deterministic vs probabilistic]

Deterministic: the same input takes the same path every time. Probabilistic: the same input can take any of many paths.

The first piece of your AI mental model is to **never assume you are guaranteed to get the same answer every time**.

When the AI model decides to pick a path, how does it determine what to output? Under the hood, these models are predicting the next chunk of text to respond based on two things:

1. The information the model was "trained" on
2. What you provide the model as an input, called a "prompt"

Given a prompt like "What is the meaning of life? Respond with a single word," the model predicts the next word to display. This has two important implications:

1. The same model and prompt can give a **different response to the same question**
2. **Models don't always follow your instructions**, including a one-word constraint

**Check your understanding: Which statement best describes AI model responses?**

## Choosing a model

How do you know which model to use?

AI models vary in their level of intelligence, speed to respond, cost, and areas of expertise. Some models are fast and cheap, but cannot solve deeper technical problems which require more thinking.

Other models are slower and more expensive, but can "think" and work on problems for significantly longer when you have more complicated tasks.

\[Figure: AI Model Comparison Chart showing different models plotted by intelligence vs speed vs cost]

Smartest models at the top, smart at the bottom; slower on the left, faster on the right. GPT-5: smartest, slower. Ideal model: smartest, faster. Sonnet 3.5: smart, slower. Gemini Flash: smart, faster.

The ultimate goal is a model that is incredibly smart, extremely fast, and affordable. Whether that model exists today is a question of your use case.

**For building software, current models are strong at a variety of coding tasks.**

New models are released almost every month, and the state of the art in AI is continuously being redefined. This means you can expect to see even smarter models, which are more capable of solving coding, planning, or other tasks for building software in the future.

## Modalities

You can also interact with models in different ways, or "modalities". For example, through text into a chatbot, generating an image, talking to a virtual AI, or even generating video from prompts.

Model quality is improving rapidly, so it's important to pay attention to the latest model releases. For example, video generation models were poor a few years ago, but are now realistic.

For building software, using different modalities might look like:

1. Using text to describe the product or feature you want to build, working with the AI together to define a plan
2. Using images to share mockups or designs for the UI you're trying to build, or providing feedback back to the AI model if the spacing or colors aren't right
3. Using voice to transcribe what you're saying into an input for the AI model, saving you from needing to type out long or detailed instructions

Before using AI models effectively, it helps to understand their limitations. That's the next chapter.
