#### Guides

# Data science

Grok Build provides integrated tooling for data science development through reproducible environments, notebook
support, and AI-powered code assistance. This guide covers essential setup patterns for Python, R, and SQL
workflows.

## Notebook development

> [!NOTE]
>
> For full notebook support, download the Jupyter (id: ms-toolsai.jupyter) extension, published by ms-toolsai.

Grok Build supports both `.ipynb` and `.py` files with integrated cell execution. Tab and Agents
work within notebooks, as they do in other code files.

Key capabilities:

* **Inline cell execution** runs code directly within the editor interface
* **Tab and Agent** both understand data science libraries including pandas, NumPy, scikit-learn, and SQL magic commands

## Database integration

Databases can be integrated with Grok Build through two main mechanisms: MCP servers and Extensions.

* **MCP Servers** let your Agents connect with your databases
* **Extensions** integrate your broader editor with your databases

### Via MCP

MCP servers allow your agent to make queries directly against your database. This allows your agent to choose to query your database, write the appropriate query, run the command and analyze outputs, all as part of an ongoing task.

For example, you can connect a Postgres database to Grok Build by adding the following [MCP config](https://github.com/modelcontextprotocol/servers-archived/tree/main/src/postgres):

```json
{
  "mcpServers": {
    "postgres": {
      "command": "npx",
      "args": [
        "-y",
        "@modelcontextprotocol/server-postgres",
        "postgresql://localhost/mydb"
      ]
    }
  }
}
```

For more on MCP, see the [MCP documentation](/build/agents-window/mcp).

\[Figure: An agent querying Postgres through its MCP server: asked which plans churned most last quarter, it runs a SQL query with the postgres server's query tool after approval and answers from the rows returned.]

### Via extensions

Install database-specific extensions (PostgreSQL, BigQuery, SQLite, Snowflake) to execute queries directly from the editor. This eliminates context switching between tools and enables AI assistance for query optimization.

```text
-- Grok Build provides suggestions for indexes, window functions, and query optimization
SELECT
    user_id,
    event_type,
    COUNT(*) as event_count,
    RANK() OVER (PARTITION BY user_id ORDER BY COUNT(*) DESC) as frequency_rank
FROM events
WHERE created_at >= NOW() - INTERVAL '7 days'
GROUP BY user_id, event_type;
```

Use Agents to analyze slow queries, suggest performance improvements, or generate visualization code for query results. Grok Build understands SQL context and can recommend appropriate chart types based on your data structure.

## Data visualization

Grok Build's AI assistance extends to data visualization libraries including Matplotlib, Plotly, and Seaborn. The agent can generate code for data visualization, helping you quickly and easily explore data, while creating a replicable and shareable artifact.

```pythonWithoutSDK
import plotly.express as px
import pandas as pd

# AI suggests relevant plot types based on data columns
df = pd.read_csv('sales_data.csv')
fig = px.scatter(df, x='advertising_spend', y='revenue',
                 color='region', size='customer_count',
                 title='Revenue vs Advertising Spend by Region')
fig.show()
```

\[Figure: The agent charting in a notebook: its Plotly cell plots revenue against advertising spend, coloured by region and sized by customer count, and the scatter it drew.]

## Frequently asked questions

**Can I use existing Jupyter notebooks?**
Yes, Grok Build opens `.ipynb` files with full cell execution and AI completion support.

**How do I handle large datasets that don't fit in memory?**
Use distributed computing libraries like Dask or connect to Spark clusters through Remote-SSH connections to larger machines.

**Does Grok Build support R and SQL files?**
Yes, Grok Build provides AI assistance and syntax highlighting for R scripts (`.R`) and SQL files (`.sql`).

**What's the recommended way to share development environments?**
Commit the `.devcontainer` folder to version control. Team members can rebuild the environment automatically when opening the project.

**How do I debug data processing pipelines?**
Use Grok Build's integrated debugger with breakpoints in Python scripts, or ask the agent to analyze and explain complex data transformations step by step.

## Environment reproducibility

### Development containers

Development containers help you ensure consistent runtimes and dependencies across team members and deployment environments. They can eliminate environment-specific bugs and reduce onboarding time for new team members.

To use a development container, start by creating a `.devcontainer` folder in your repository root. Next, create a `devcontainer.json`, `Dockerfile`, and `requirements.txt` file.

```json
{
  "name": "ds-env",
  "build": { "dockerfile": "Dockerfile" },
  "features": {
    "ghcr.io/devcontainers/features/python:1": { "version": "3.11" }
  },
  "postCreateCommand": "pip install -r requirements.txt"
}
```

```text
# .devcontainer/Dockerfile
FROM mcr.microsoft.com/devcontainers/python:3.11
COPY requirements.txt .
RUN pip install --upgrade pip && \
    pip install -r requirements.txt
```

```text
# requirements.txt
pandas==2.3.0
numpy
# add other dependencies you need for your project
```

Grok Build will automatically detect the devcontainer and prompt you to reopen your project within a container. Alternatively, you can manually reopen in a container using the Command Palette (`Cmd+Shift+P` / `Ctrl+Shift+P`) and searching for `Reopen in Container`.

Development containers provide several advantages:

* **Dependency isolation** prevents conflicts between projects
* **Reproducible builds** ensure consistent behavior across development and production environments
* **Simplified onboarding** allows new team members to start immediately without manual setup

### Remote development with SSH

When your analysis requires additional compute resources, GPUs, or access to private datasets, connect to remote machines while maintaining your local development environment.

1. Provision a cloud instance or access an on-premises server with required resources
2. Clone your repository to the remote machine, including the `.devcontainer` configuration
3. Connect from Grok Build: `Cmd+Shift+P` / `Ctrl+Shift+P` → "Remote-SSH: Connect to Host"

This approach maintains consistent tooling while scaling compute resources as needed. The same development container configuration works across local and remote environments.
