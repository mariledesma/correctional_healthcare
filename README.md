# Correctional Healthcare Risk and Compliance Management System

## Project Overview

This project is a full-stack database application developed for CSCI 5560 (Database Management Systems) at Middle Tennessee State University.

The goal of this project is to store, manage, and analyze correctional healthcare facility data. The system combines facility information, compliance checks, hospital utilization, and staffing records to calculate an operational risk score for each facility.

The application includes a React frontend, Rust REST API, PostgreSQL database, Redis caching, and an interactive facility map.

The project originally used Python and FastAPI for the backend. I later migrated the backend to Rust using Axum and SQLx to explore a different approach to API development, database access, and performance.

The application currently runs locally using Docker Compose.

## Technology Stack

| Component | Technology | Purpose |
|---|---|---|
| Frontend | React, JavaScript, Vite | Web interface and dashboard |
| Backend | Rust, Axum | REST API and application logic |
| Asynchronous Runtime | Tokio | Handles asynchronous operations |
| Database Access | SQLx | Executes PostgreSQL queries |
| Database | PostgreSQL 17 | Stores relational data |
| Spatial Database | PostGIS 3.5 | Geographic and distance queries |
| Caching | Redis 7 | Stores reusable dashboard responses |
| Web Server | Nginx | Serves React and routes API requests |
| Maps | Leaflet | Interactive geographic visualization |
| Containers | Docker, Docker Compose | Runs the services together |

## 1. Requirements

Before running the project, make sure the following are available:

- Docker Desktop
- A web browser, such as Google Chrome
- A copy of the project folder
- VS Code or another code editor (optional)

Docker Desktop must be installed and running before starting the application.

**Note:** Rust, PostgreSQL, Redis, and Node.js do not need to be started individually when using the Docker setup. Docker handles the application services.

## 2. Open the Project

Open Terminal and navigate to the main project directory.

If the project is already downloaded:

```bash
cd correctional-healthcare
```

If you are using VS Code, you can also open the project folder and use its integrated terminal.

Make sure you are in the main `correctional-healthcare` directory, not the `backend` or `frontend` folder.

This is where the Docker Compose configuration should be located.

You can check the files using:

```bash
ls
```

You should be able to locate the project's backend, frontend, and Docker configuration files.

## 3. Start Docker Desktop

Open Docker Desktop and make sure Docker Engine is running.

You do not need to manually create or start the PostgreSQL, Redis, Rust, or Nginx containers.

Docker Compose will manage these services.

## 4. Build and Run the Application

From the main project directory, run:

```bash
docker compose up -d --build
```

This command:

1. Builds the Docker images using the project configuration.
2. Creates the required containers if they do not already exist.
3. Starts the frontend, backend, database, and Redis services.
4. Runs the containers in the background.

The `-d` option means the containers continue running without keeping the terminal occupied.

The `--build` option rebuilds application images, which is useful after making code changes.

If the images have already been built and there are no code changes, you can usually start the application with:

```bash
docker compose up -d
```

## 5. Check That the Containers Are Running

After starting the application, run:

```bash
docker compose ps
```

You should see four services:

| Service | Description |
|---|---|
| web | Nginx serving the React frontend |
| api | Rust backend using Axum |
| db | PostgreSQL database with PostGIS |
| redis | Redis caching service |

The containers should show a running status. Services with configured health checks may also display `healthy`.

If a container is not running, check its logs before continuing.

For example:

```bash
docker compose logs --tail=100 api
```

This displays recent backend output and can help identify configuration or database connection errors.

## 6. Open the Website

Once the containers are running, open a web browser and enter:

**http://localhost:8080**

This is the local address for the application.

The browser communicates with Nginx, which serves the React frontend and forwards API requests to the Rust backend.

The Rust backend handles the requests and retrieves information from PostgreSQL. Redis can be used to reuse cached dashboard responses.

You do not need to separately run `npm run dev` or `cargo run` when using Docker Compose.

## 7. Check the Backend API

To confirm that the Rust backend is responding, open Terminal and run:

```bash
curl -i http://localhost:8080/api/health
```

A successful response should include HTTP status `200` and a JSON response similar to:

```json
{
  "status": "healthy"
}
```

The health endpoint also checks whether the backend can communicate with PostgreSQL.

Most other API endpoints require an authenticated session.

For example, requesting protected facility information without logging in may return:

```text
HTTP 401 Unauthorized
```

This is expected behavior because the backend protects facility data using authentication.

## 8. Database and First-Time Setup

The application uses PostgreSQL to store facility records and the related operational data.

The four main tables are:

- `facility` — facility names, locations, and identifying information.
- `compliance_check` — compliance records and violations.
- `hospital_utilization` — hospital visits and related utilization data.
- `staffing_risk` — staffing levels, vacancies, and staffing snapshots.

Additional database tables support user accounts, login sessions, audit history, and cache revision tracking.

### Existing Local Installation

If the application has already been configured and the Docker database contains records, the existing data should remain available when restarting the containers.

You do not need to import the CSV files every time the application starts.

### New Installation

A completely new environment may require additional initial setup, including:

1. Configuring the required environment variables.
2. Applying database migrations.
3. Importing the facility and operational datasets.
4. Creating the first administrator account.

The project includes database migration files under `backend/migrations` and example environment configuration under `backend/.env.example`.

Use the project's database initialization and administrator setup procedures for these first-time tasks. Simply starting Docker does not guarantee that a new, empty database will contain the original datasets or an administrator account.

Do not include real database passwords or administrator credentials in the README or commit them to GitHub.

## 9. Log In to the Application

Open:

```text
http://localhost:8080
```

Enter the username and password of an existing account.

The application supports three user roles:

| Role | Permissions |
|---|---|
| Viewer | Can view facility records and risk information |
| Editor | Can view, create, and update operational records |
| Administrator | Can manage records, delete records, manage users, and review audit history |

The backend verifies user permissions before allowing protected operations.

Passwords are protected with Argon2id hashing. Authentication uses session tokens, and the database stores hashed versions of those tokens.

If no administrator account has been created yet, one must be initialized using the backend's administrator setup functionality.

## 10. Using the Application

After logging in, the application provides several features.

### Dashboard

The main dashboard displays a summary of the database, including facility counts, compliance records, hospital utilization, staffing data, and calculated facility risks.

The information is retrieved from PostgreSQL through the Rust API.

### Facilities

The Facilities page displays the correctional facilities stored in the database.

Users can search and filter records by location, including state and county.

Each facility has a unique `facility_id` that connects it to the other operational tables.

### Compliance Checks

This section allows authorized users to view and manage compliance records.

Depending on their role, users can create, retrieve, update, and delete records.

These operations are processed through the Rust REST API and stored in PostgreSQL.

### Hospital Utilization and Staffing

These sections display hospital visits and staffing information associated with facilities.

The system uses these datasets when calculating facility-level operational risks.

For staffing, the backend can select the latest available snapshots rather than treating every historical record as current.

### Facility Risk Analysis

The risk scoring system combines three indicators:

- Compliance risk: 40%
- Hospital utilization risk: 30%
- Staffing risk: 30%

The overall score is calculated using the weighted components.

If some components are missing, the system adjusts the effective weights based on the available information.

The score is intended to represent operational risk. It is not a clinically validated prediction model.

### Facility Map

The interactive map uses Leaflet to display facility locations and calculated risk percentages.

Users can filter facilities by location, click markers to view facility information, and examine geographic patterns.

PostGIS also supports nearby-facility searches using geographic coordinates and a selected radius.

### User Accounts and Audit History

Administrators can manage user accounts and view database audit history.

Audit logging tracks changes to records, including the type of operation, affected table, timestamp, and previous or updated values.

PostgreSQL triggers record these changes within the same database transactions as the modifications.

## 11. Redis Caching

Redis is used to cache reusable dashboard responses.

This reduces the need to rebuild the complete dashboard data for every request.

The backend checks the current database revision and uses it when identifying valid cached responses.

When relevant database records change, the revision is updated so that older cached responses are no longer used.

The backend can also use an in-memory cache.

To check whether Redis is responding, run:

```bash
docker compose exec redis redis-cli ping
```

A successful response is:

```text
PONG
```

Redis is used for caching, not permanent storage of the healthcare facility records. PostgreSQL remains the main database.

## 12. Running Backend Tests

The Rust backend includes automated tests for application functionality.

These cover areas such as risk calculations, record operations, validation, authentication, and caching behavior.

If Rust and Cargo are installed locally, navigate to the backend directory:

```bash
cd backend
```

Then run:

```bash
cargo test
```

Cargo will compile and execute the Rust tests.

The terminal displays the number of tests passed, failed, or ignored.

Afterward, return to the main project directory:

```bash
cd ..
```

Testing the Rust source locally requires a working Rust toolchain and any database or service dependencies needed by the integration tests. It is separate from the normal Docker startup process.

## 13. Viewing Docker Logs

If something is not working, Docker provides logs for each service.

To view all recent logs:

```bash
docker compose logs --tail=100
```

To view the Rust backend logs:

```bash
docker compose logs -f api
```

To view PostgreSQL logs:

```bash
docker compose logs -f db
```

To view Redis logs:

```bash
docker compose logs -f redis
```

To view Nginx logs:

```bash
docker compose logs -f web
```

Press `Control + C` to stop following the logs. This does not stop the containers.

## 14. Stopping and Restarting the Application

To stop the running services:

```bash
docker compose stop
```

This stops the containers without removing them.

To restart the services:

```bash
docker compose up -d
```

To stop and remove the application containers and networks:

```bash
docker compose down
```

This normally preserves Docker named volumes, including the PostgreSQL data volume.

**Important:** Avoid running the following command unless you intentionally want to remove the project's named volumes:

```bash
docker compose down -v
```

Removing the database volume can delete locally stored database records.

## 15. Troubleshooting

### Website Does Not Open

First, confirm that Docker Desktop is running.

Then check the container status:

```bash
docker compose ps
```

If services are stopped, run:

```bash
docker compose up -d
```

Check that another application is not already using port 8080.

### Backend Returns an Error

Check the Rust API logs:

```bash
docker compose logs --tail=100 api
```

Also verify that PostgreSQL is running:

```bash
docker compose ps db
```

### Dashboard Does Not Show Data

Check that the database service is running and that the expected datasets have been imported.

A new database will not automatically contain the facility records unless the data initialization process has been completed.

Also check the browser's Developer Tools under the Network tab for failed API requests.

### Login Is Not Working

Verify that the administrator or user account exists and that the correct credentials are being used.

An HTTP 401 response indicates that authentication was not accepted or that a valid session is missing.

### Code Changes Are Not Appearing

If you changed the frontend or backend code, rebuild the containers:

```bash
docker compose up -d --build
```

Then refresh the browser.

### Redis Is Not Responding

Check Redis:

```bash
docker compose ps redis
```

Then review its logs:

```bash
docker compose logs --tail=100 redis
```

The system still requires PostgreSQL even when cached responses are available.

## 16. Project Deployment

The current application is configured to run locally using Docker Compose.

The system uses four main services:

```text
Browser
   |
   v
Nginx / React
   |
   v
Rust REST API
   |
   +------ PostgreSQL / PostGIS
   |
   +------ Redis Cache
```

The repository also includes a `render.yaml` configuration file prepared for future cloud deployment.

However, the application has not been deployed to a cloud service. The current working implementation runs locally through Docker.

## 17. Project Summary

This project demonstrates how a relational database can be integrated into a complete web application.

It includes SQL queries, joins, aggregations, indexes, primary and foreign keys, CRUD operations, transaction-based auditing, and spatial queries.

The application also includes a Rust REST API, user authentication, role-based access control, Redis caching, and Docker containerization.

The final result is a database-driven application that organizes correctional healthcare operational records and provides facility-level risk analysis through an interactive dashboard.

---

**Developed by:** Maria Vargas-Ledesma  
**Course:** CSCI 5560 — Database Management Systems  
**University:** Middle Tennessee State University